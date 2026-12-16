<script lang="ts">
  // The vault as a graph on a canvas. d3-force only computes positions (ADR 0011); drawing,
  // panning, zooming and dragging are here.
  import { onMount, untrack } from "svelte";
  import {
    forceCollide,
    forceLink,
    forceManyBody,
    forceSimulation,
    forceX,
    forceY,
    type Simulation,
    type SimulationLinkDatum,
    type SimulationNodeDatum,
  } from "d3-force";
  import type { GraphData, GraphNode } from "../../lib/vault/graph";

  interface Node extends GraphNode, SimulationNodeDatum {
    r: number;
  }
  type Link = SimulationLinkDatum<Node> & { source: Node; target: Node };

  let {
    data,
    selected,
    highlight,
    label,
    onopen,
    onboard,
  }: {
    data: GraphData;
    /** Path of the open note. */
    selected: string | null;
    /** Node ids the search matched; null when there is no search. */
    highlight: Set<string> | null;
    label: string;
    onopen: (path: string) => void;
    onboard: (id: string) => void;
  } = $props();

  const MIN_K = 0.2;
  const MAX_K = 4;
  /** From this zoom on, every label is drawn. */
  const LABELS_K = 1.2;

  let wrap: HTMLDivElement;
  let canvas: HTMLCanvasElement;
  let width = 0;
  let height = 0;
  let dpr = 1;
  /** Screen = world × k + (x, y). */
  const view = { k: 1, x: 0, y: 0 };
  let nodes: Node[] = [];
  let links: Link[] = [];
  let byId = new Map<string, Node>();
  let neighbors = new Map<string, Set<string>>();
  let sim: Simulation<Node, Link> | null = null;
  let hovered: Node | null = null;
  /** Once the author pans or zooms, the view is theirs: new data no longer refits it. */
  let interacted = false;
  const reduced = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;

  const radius = (n: GraphNode) => (n.kind === "board" ? 7 : 3.5) + Math.sqrt(n.degree) * 1.8;

  function build(d: GraphData) {
    const before = new Map(nodes.map((n) => [n.id, n]));
    nodes = d.nodes.map((n) => {
      const old = before.get(n.id);
      return { ...n, r: radius(n), x: old?.x, y: old?.y, vx: old?.vx, vy: old?.vy };
    });
    byId = new Map(nodes.map((n) => [n.id, n]));
    links = d.links.map((l) => ({ source: byId.get(l.source)!, target: byId.get(l.target)! }));
    neighbors = new Map(nodes.map((n) => [n.id, new Set<string>()]));
    for (const l of links) {
      neighbors.get(l.source.id)!.add(l.target.id);
      neighbors.get(l.target.id)!.add(l.source.id);
    }
    if (hovered) hovered = byId.get(hovered.id) ?? null;

    sim?.stop();
    sim = forceSimulation<Node, Link>(nodes)
      .force("link", forceLink<Node, Link>(links).distance(70).strength(0.5))
      .force("charge", forceManyBody<Node>().strength(-180).distanceMax(600))
      .force("collide", forceCollide<Node>((n) => n.r + 6))
      // Weak pulls to the middle keep notes without links on screen.
      .force("x", forceX<Node>(0).strength(0.05))
      .force("y", forceY<Node>(0).strength(0.05))
      .stop();
    // Most of the layout is computed before the first frame, so the graph opens in place
    // and only settles; with reduced motion it opens already settled.
    const fresh = before.size === 0;
    sim.tick(reduced ? 300 : fresh ? 120 : 0);
    if (!interacted) fit();
    draw();
    if (!reduced) {
      sim.alpha(fresh ? 0.3 : 0.25).on("tick", draw).restart();
    }
  }

  function fit() {
    if (!nodes.length || !width || !height) return;
    let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
    for (const n of nodes) {
      x0 = Math.min(x0, n.x! - n.r);
      y0 = Math.min(y0, n.y! - n.r);
      x1 = Math.max(x1, n.x! + n.r);
      y1 = Math.max(y1, n.y! + n.r);
    }
    const pad = 60;
    view.k = Math.max(MIN_K, Math.min(1.6, (width - pad * 2) / (x1 - x0 || 1), (height - pad * 2) / (y1 - y0 || 1)));
    view.x = width / 2 - ((x0 + x1) / 2) * view.k;
    view.y = height / 2 - ((y0 + y1) / 2) * view.k;
  }

  function draw() {
    const ctx = canvas?.getContext("2d");
    if (!ctx || !width) return;
    const css = getComputedStyle(canvas);
    const v = (c: string) => (c.startsWith("--") ? css.getPropertyValue(c).trim() : c);
    const accent = v("--accent");
    const focus = hovered ?? (selected ? (byId.get(`n:${selected}`) ?? null) : null);
    const near = focus ? neighbors.get(focus.id)! : null;
    const lit = (n: Node) => (highlight ? highlight.has(n.id) : !near || n === focus || near.has(n.id));

    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, width, height);
    ctx.translate(view.x, view.y);
    ctx.scale(view.k, view.k);

    ctx.lineWidth = 1 / view.k;
    for (const l of links) {
      const on = focus !== null && (l.source === focus || l.target === focus);
      ctx.globalAlpha = highlight && !(highlight.has(l.source.id) && highlight.has(l.target.id)) ? 0.3 : 1;
      ctx.strokeStyle = on ? accent : v("--graph-edge");
      ctx.lineWidth = (on ? 1.6 : 1) / view.k;
      ctx.beginPath();
      ctx.moveTo(l.source.x!, l.source.y!);
      ctx.lineTo(l.target.x!, l.target.y!);
      ctx.stroke();
    }

    for (const n of nodes) {
      ctx.globalAlpha = lit(n) ? 1 : 0.2;
      ctx.fillStyle = v(n.color);
      ctx.beginPath();
      if (n.kind === "board") {
        // Boards are diamonds, so they read as Pauta and not as notes.
        const s = n.r * 1.25;
        ctx.moveTo(n.x!, n.y! - s);
        ctx.lineTo(n.x! + s, n.y!);
        ctx.lineTo(n.x!, n.y! + s);
        ctx.lineTo(n.x! - s, n.y!);
        ctx.closePath();
      } else {
        ctx.arc(n.x!, n.y!, n.r, 0, Math.PI * 2);
      }
      ctx.fill();
      if (n.path !== null && n.path === selected) {
        ctx.strokeStyle = accent;
        ctx.lineWidth = 2.5 / view.k;
        ctx.beginPath();
        ctx.arc(n.x!, n.y!, n.r + 4 / view.k, 0, Math.PI * 2);
        ctx.stroke();
      }
    }

    // Labels are drawn in screen pixels: text scaled to a fractional size gets uneven
    // letter spacing in WebKit.
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.font = `12px ${css.getPropertyValue("--font-ui") || "sans-serif"}`;
    ctx.textAlign = "center";
    ctx.textBaseline = "top";
    ctx.lineJoin = "round";
    ctx.lineWidth = 3;
    ctx.strokeStyle = v("--bg");
    ctx.fillStyle = v("--text");
    for (const n of nodes) {
      const show = view.k >= LABELS_K || n.kind === "board" || n === focus || near?.has(n.id) || highlight?.has(n.id) || n.path === selected;
      if (!show) continue;
      ctx.globalAlpha = lit(n) ? 1 : 0.35;
      const x = n.x! * view.k + view.x;
      const y = (n.y! + n.r * (n.kind === "board" ? 1.25 : 1)) * view.k + view.y + 3;
      ctx.strokeText(n.label, x, y);
      ctx.fillText(n.label, x, y);
    }
    ctx.globalAlpha = 1;
  }

  function world(e: PointerEvent | WheelEvent) {
    return { x: (e.offsetX - view.x) / view.k, y: (e.offsetY - view.y) / view.k };
  }

  function hit(e: PointerEvent): Node | null {
    const p = world(e);
    const slack = 4 / view.k;
    for (let i = nodes.length - 1; i >= 0; i--) {
      const n = nodes[i];
      if (Math.hypot(n.x! - p.x, n.y! - p.y) <= n.r + slack) return n;
    }
    return null;
  }

  let drag: { node: Node | null; sx: number; sy: number; vx: number; vy: number; moved: boolean } | null = null;

  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    canvas.setPointerCapture(e.pointerId);
    drag = { node: hit(e), sx: e.offsetX, sy: e.offsetY, vx: view.x, vy: view.y, moved: false };
  }

  function move(e: PointerEvent) {
    if (!drag) {
      const h = hit(e);
      if (h !== hovered) {
        hovered = h;
        canvas.style.cursor = h ? "pointer" : "grab";
        draw();
      }
      return;
    }
    const dx = e.offsetX - drag.sx;
    const dy = e.offsetY - drag.sy;
    if (!drag.moved && Math.hypot(dx, dy) < 4) return;
    drag.moved = true;
    interacted = true;
    if (drag.node) {
      const p = world(e);
      drag.node.fx = drag.node.x = p.x;
      drag.node.fy = drag.node.y = p.y;
      if (reduced) draw();
      else sim?.alphaTarget(0.2).restart();
    } else {
      view.x = drag.vx + dx;
      view.y = drag.vy + dy;
      draw();
    }
  }

  function up(e: PointerEvent) {
    if (!drag) return;
    const { node, moved } = drag;
    drag = null;
    if (!node) return;
    node.fx = node.fy = null;
    sim?.alphaTarget(0);
    // A gesture the system cancelled is not a click.
    if (moved || e.type === "pointercancel") return;
    if (node.kind === "note" && node.path) onopen(node.path);
    else if (node.board) onboard(node.board);
  }

  function leave() {
    if (hovered && !drag) {
      hovered = null;
      draw();
    }
  }

  function wheel(e: WheelEvent) {
    e.preventDefault();
    interacted = true;
    const k = Math.max(MIN_K, Math.min(MAX_K, view.k * Math.exp(-e.deltaY * 0.0015)));
    const p = world(e);
    view.x = e.offsetX - p.x * k;
    view.y = e.offsetY - p.y * k;
    view.k = k;
    draw();
  }

  function resize() {
    dpr = window.devicePixelRatio || 1;
    width = wrap.clientWidth;
    height = wrap.clientHeight;
    canvas.width = Math.round(width * dpr);
    canvas.height = Math.round(height * dpr);
    canvas.style.width = `${width}px`;
    canvas.style.height = `${height}px`;
    if (!interacted) fit();
    draw();
  }

  $effect(() => {
    const d = data;
    // Only new data rebuilds; a new selection or search only redraws (the effect below).
    untrack(() => build(d));
  });

  $effect(() => {
    void selected;
    void highlight;
    draw();
  });

  onMount(() => {
    const sizes = new ResizeObserver(resize);
    sizes.observe(wrap);
    // Wheel listeners from the template are passive; zooming must keep the page from scrolling.
    canvas.addEventListener("wheel", wheel, { passive: false });
    // The theme can change while the graph is open (the setting or the system).
    const themes = new MutationObserver(draw);
    themes.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });
    const scheme = matchMedia("(prefers-color-scheme: dark)");
    scheme.addEventListener("change", draw);
    return () => {
      sim?.stop();
      sizes.disconnect();
      themes.disconnect();
      scheme.removeEventListener("change", draw);
      canvas.removeEventListener("wheel", wheel);
    };
  });
</script>

<div class="graph" bind:this={wrap} role="img" aria-label={label}>
  <canvas
    bind:this={canvas}
    aria-hidden="true"
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={up}
    onpointerleave={leave}
  ></canvas>
</div>

<style>
  .graph {
    position: absolute;
    inset: 0;
    overflow: hidden;
  }

  canvas {
    display: block;
    cursor: grab;
    touch-action: none;
  }
</style>
