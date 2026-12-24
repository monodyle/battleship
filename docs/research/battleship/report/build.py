#!/usr/bin/env python3
"""Builds index.html, the final report of the research run.

Run from the repository root:  python3 docs/research/battleship/report/build.py
The numbers come from data.json next to this file. The two benchmark outputs
(baseline and final) are read from text files and embedded, also as data URLs.
"""
import base64
import html
import json
import pathlib

HERE = pathlib.Path(__file__).parent
DATA = json.loads((HERE / "data.json").read_text())
BASELINE = (HERE.parent / "baseline" / "bench-set-B.txt").read_text()
FINAL = (HERE / "final-bench-set-B.txt").read_text()


def esc(text):
    return html.escape(str(text))


def data_url(text):
    return "data:text/plain;base64," + base64.b64encode(text.encode()).decode()


def table(head, rows, numeric=()):
    out = ["<div class='scroll'><table><thead><tr>"]
    out += [f"<th{' class=num' if i in numeric else ''}>{esc(h)}</th>" for i, h in enumerate(head)]
    out.append("</tr></thead><tbody>")
    for row in rows:
        out.append("<tr>")
        for i, cell in enumerate(row):
            text = cell if isinstance(cell, str) and cell.startswith("<a ") else esc(cell)
            out.append(f"<td{' class=num' if i in numeric else ''}>{text}</td>")
        out.append("</tr>")
    out.append("</tbody></table></div>")
    return "".join(out)


cards = "".join(
    f"<div class='card'><div class='label'>{esc(c['label'])}</div><div class='value'>{esc(c['value'])}</div>"
    f"<div class='note'>{esc(c['note'])}</div></div>"
    for c in DATA["cards"]
)

turn_rows = []
for t in DATA["turns"]:
    link = f"<a href='../progression/turn-{t['research']}.md'>turn-{t['research']}.md</a>" if t.get("research") else "-"
    turn_rows.append([t["turn"], t["kind"], t["what"], t.get("before", "-"), t.get("after", "-"), t.get("change", "-"), t["verdict"], link])

strategy_rows = [
    [s["name"], s["what"], s["a"], s["b"], s["median"], s["worst"], s["win"], s["p95"], s["games"], s["status"]]
    for s in DATA["strategies"]
]
learn_rows = [[r["opponent"], r["habit"], r["bot"], r["opp"], r["wins"]] for r in DATA["learning"]]
course_rows = [[b, f"{x:+.2f}", f"{y:+.2f}"] for b, x, y in zip(DATA["course"]["blocks"], DATA["course"]["before"], DATA["course"]["after"])]

page = f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Battleship bot: research report</title>
<style>
:root {{
  color-scheme: light;
  --page: #f9f9f9; --surface: #ffffff; --text: #191919; --muted: #666666;
  --grid: #e7e7e7; --axis: #c2c2c2; --border: rgba(11,11,11,0.10);
  --series-1: #257de0; --series-2: #f47230; --good: #006c10;
}}
@media (prefers-color-scheme: dark) {{
  :root {{
    color-scheme: dark;
    --page: #0b0b0b; --surface: #191919; --text: #efefef; --muted: #9c9c9c;
    --grid: #303030; --axis: #474747; --border: rgba(255,255,255,0.10);
    --series-1: #338ced; --series-2: #e76624; --good: #53c556;
  }}
}}
* {{ box-sizing: border-box; }}
body {{ margin: 0; background: var(--page); color: var(--text); font: 15px/1.5 system-ui, -apple-system, "Segoe UI", sans-serif; }}
main {{ max-width: 1040px; margin: 0 auto; padding: 24px 16px 64px; }}
h1 {{ font-size: 26px; margin: 0 0 4px; }}
h2 {{ font-size: 19px; margin: 40px 0 8px; }}
h3 {{ font-size: 15px; margin: 0 0 2px; }}
p {{ margin: 8px 0; max-width: 78ch; }}
.muted, .note, figcaption {{ color: var(--muted); font-size: 13px; }}
.cards {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(190px, 1fr)); gap: 12px; margin: 16px 0; }}
.card, figure, .panel {{ background: var(--surface); border: 1px solid var(--border); border-radius: 8px; padding: 14px 16px; margin: 0; }}
.card .label {{ color: var(--muted); font-size: 13px; }}
.card .value {{ font-size: 26px; font-weight: 600; }}
figure {{ margin: 12px 0; position: relative; }}
svg {{ display: block; width: 100%; height: auto; overflow: visible; }}
svg text {{ fill: var(--muted); font-size: 12px; font-family: inherit; }}
svg text.strong {{ fill: var(--text); }}
.legend {{ display: flex; gap: 16px; font-size: 13px; color: var(--muted); margin: 4px 0; }}
.legend i {{ display: inline-block; width: 16px; height: 2px; vertical-align: middle; margin-right: 6px; }}
.scroll {{ overflow-x: auto; }}
table {{ border-collapse: collapse; width: 100%; font-size: 13px; }}
th, td {{ text-align: left; padding: 6px 8px; border-bottom: 1px solid var(--grid); vertical-align: top; }}
th {{ color: var(--muted); font-weight: 600; }}
.num {{ text-align: right; font-variant-numeric: tabular-nums; white-space: nowrap; }}
.pair {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(320px, 1fr)); gap: 12px; }}
pre {{ font: 11px/1.4 ui-monospace, Menlo, Consolas, monospace; overflow-x: auto; margin: 8px 0 0; white-space: pre; }}
a {{ color: var(--series-1); }}
#tip {{ position: fixed; pointer-events: none; background: var(--surface); border: 1px solid var(--border); border-radius: 6px;
  padding: 6px 9px; font-size: 13px; box-shadow: 0 2px 10px rgba(0,0,0,.15); display: none; z-index: 5; }}
#tip b {{ color: var(--text); }}
#tip i {{ display: inline-block; width: 12px; height: 2px; vertical-align: middle; margin-right: 6px; }}
details {{ margin-top: 8px; }}
summary {{ cursor: pointer; color: var(--muted); font-size: 13px; }}
li {{ margin: 4px 0; max-width: 78ch; }}
</style>
</head>
<body>
<main>
<h1>Battleship bot: research report</h1>
<p class="muted">{esc(DATA['subtitle'])}</p>

<div class="cards">{cards}</div>

<h2>Strength: shots to sink the fleet</h2>
<p>{esc(DATA['strength_text'])}</p>
<figure>
<h3>Mean shots to sink the whole fleet, seed set B, lower is better</h3>
<div class="muted">Each strategy shot at the same 10,000 hidden fleets. Dashed lines: the baseline of turn 000 and the best kept state.</div>
<div id="chart-strength"></div>
</figure>
{table(['Strategy', 'What it does', 'Mean, set A', 'Mean, set B', 'Median', 'Worst 5%', 'Wins against density', 'p95 per move', 'Games per set', 'Status'], strategy_rows, numeric=(2, 3, 4, 5, 6, 7, 8))}
<p class="note">{esc(DATA['strategy_note'])}</p>

<h2>Learning: gain over a series of 50 games</h2>
<p>{esc(DATA['learning_text'])}</p>
<div class="pair">
<figure>
<h3>The bot needs fewer shots</h3>
<div class="muted">Shots saved per game by the memory, set B, 400 series. Opponents with a placing habit.</div>
<div id="chart-learn-bot"></div>
<figcaption>{esc(DATA['favourites_note'])}</figcaption>
</figure>
<figure>
<h3>The opponent needs more shots</h3>
<div class="muted">Extra shots per game that the opponent needs, set B, 400 series. Opponents with a search habit.</div>
<div id="chart-learn-opp"></div>
<figcaption>{esc(DATA['placement_note'])}</figcaption>
</figure>
</div>
{table(['Opponent', 'Habit', 'Bot shots saved', 'Extra opponent shots', 'Win rate of the bot'], learn_rows, numeric=(2, 3, 4))}

<h2>An opponent who changes habits</h2>
<p>{esc(DATA['course_text'])}</p>
<figure>
<h3>Shots saved by the memory against the switcher, by block of 5 games, set B</h3>
<div class="muted">The switcher hides on the edges for 25 games, then in the middle. Above 0: the memory helps.</div>
<div class="legend"><span><i style="background:var(--series-1)"></i>with the change test (turn 007)</span><span><i style="background:var(--series-2)"></i>before turn 007</span></div>
<div id="chart-course"></div>
</figure>
<details><summary>Table of this chart</summary>
{table(['Games', 'Before turn 007', 'With the change test'], course_rows, numeric=(1, 2))}
</details>

<h2>Every turn</h2>
{table(['Turn', 'Kind', 'Change', 'Before', 'After', 'Change in %', 'Verdict', 'Checkpoint'], turn_rows, numeric=(0,))}

<h2>Baseline and final output, side by side</h2>
<p>{esc(DATA['outputs_text'])}</p>
<div class="pair">
<div class="panel"><h3>Baseline (turn 000), set B</h3><a download="baseline-bench-set-B.txt" href="{data_url(BASELINE)}">download as text</a><pre>{esc(BASELINE)}</pre></div>
<div class="panel"><h3>Final state, set B</h3><a download="final-bench-set-B.txt" href="{data_url(FINAL)}">download as text</a><pre>{esc(FINAL)}</pre></div>
</div>

<h2>Key findings</h2>
<ul>{''.join(f'<li>{esc(x)}</li>' for x in DATA['findings'])}</ul>

<h2>Recommended setup</h2>
<ul>{''.join(f'<li>{esc(x)}</li>' for x in DATA['setup'])}</ul>

<h2>What remains</h2>
<ul>{''.join(f'<li>{esc(x)}</li>' for x in DATA['remaining'])}</ul>

<h2>Method</h2>
<ul>{''.join(f'<li>{esc(x)}</li>' for x in DATA['method'])}</ul>
</main>
<div id="tip"></div>
<script>
const DATA = {json.dumps({k: DATA[k] for k in ('strategies', 'learning', 'course', 'reference')})};
const NS = 'http://www.w3.org/2000/svg';
const tip = document.getElementById('tip');
function el(name, attrs, parent, text) {{
  const node = document.createElementNS(NS, name);
  for (const k in attrs) node.setAttribute(k, attrs[k]);
  if (text !== undefined) node.textContent = text;
  if (parent) parent.appendChild(node);
  return node;
}}
function showTip(event, rows) {{
  tip.replaceChildren();
  for (const [value, label, color] of rows) {{
    const line = document.createElement('div');
    if (color) {{ const key = document.createElement('i'); key.style.background = color; line.appendChild(key); }}
    const strong = document.createElement('b'); strong.textContent = value; line.appendChild(strong);
    line.appendChild(document.createTextNode('  ' + label));
    tip.appendChild(line);
  }}
  tip.style.display = 'block';
  const x = Math.min(event.clientX + 14, window.innerWidth - tip.offsetWidth - 8);
  tip.style.left = x + 'px'; tip.style.top = (event.clientY + 14) + 'px';
}}
function hideTip() {{ tip.style.display = 'none'; }}

// Horizontal bars from one baseline. rows: [label, value, tooltip label]
function bars(id, rows, opts) {{
  const W = opts.width || 720, left = opts.left || 150, right = 70, rowH = 30, top = 22;
  const H = top + rows.length * rowH + 24;
  const svg = el('svg', {{viewBox: `0 0 ${{W}} ${{H}}`, role: 'img', 'aria-label': opts.label}}, document.getElementById(id));
  const lo = Math.min(0, ...rows.map(r => r[1])), hi = opts.max;
  const x = v => left + (v - lo) / (hi - lo) * (W - left - right);
  for (let t = Math.ceil(lo / opts.step) * opts.step; t <= hi + 1e-9; t += opts.step) {{
    el('line', {{x1: x(t), x2: x(t), y1: top, y2: H - 22, stroke: 'var(--grid)', 'stroke-width': 1}}, svg);
    el('text', {{x: x(t), y: H - 6, 'text-anchor': 'middle'}}, svg, String(Math.round(t * 10) / 10));
  }}
  rows.forEach((r, i) => {{
    const y = top + i * rowH + 5, h = 18, x0 = x(0), x1 = x(r[1]);
    el('text', {{x: left - 8, y: y + 13, 'text-anchor': 'end', class: 'strong'}}, svg, r[0]);
    const a = Math.min(x0, x1), w = Math.max(Math.abs(x1 - x0), 1), rr = Math.min(4, w);
    const d = x1 >= x0
      ? `M${{a}},${{y}} h${{w - rr}} a${{rr}},${{rr}} 0 0 1 ${{rr}},${{rr}} v${{h - 2 * rr}} a${{rr}},${{rr}} 0 0 1 ${{-rr}},${{rr}} h${{-(w - rr)}} z`
      : `M${{a + w}},${{y}} h${{-(w - rr)}} a${{rr}},${{rr}} 0 0 0 ${{-rr}},${{rr}} v${{h - 2 * rr}} a${{rr}},${{rr}} 0 0 0 ${{rr}},${{rr}} h${{w - rr}} z`;
    const bar = el('path', {{d, fill: 'var(--series-1)'}}, svg);
    el('text', {{x: (x1 >= x0 ? x1 + 6 : x1 - 6), y: y + 13, 'text-anchor': x1 >= x0 ? 'start' : 'end', class: 'strong'}}, svg, opts.format(r[1]));
    const hit = el('rect', {{x: left, y: y - 6, width: W - left, height: rowH, fill: 'transparent', tabindex: 0}}, svg);
    const on = e => {{ bar.setAttribute('opacity', 0.8); showTip(e.clientX === undefined ? {{clientX: 40, clientY: 40}} : e, [[opts.format(r[1]), r[2] || r[0]]]); }};
    const off = () => {{ bar.removeAttribute('opacity'); hideTip(); }};
    hit.addEventListener('pointermove', on); hit.addEventListener('pointerleave', off);
    hit.addEventListener('focus', () => {{ const b = hit.getBoundingClientRect(); on({{clientX: b.left + 40, clientY: b.top}}); }}); hit.addEventListener('blur', off);
  }});
  el('line', {{x1: x(0), x2: x(0), y1: top, y2: H - 22, stroke: 'var(--axis)', 'stroke-width': 1}}, svg);
  (opts.refs || []).forEach((ref, i) => {{
    el('line', {{x1: x(ref[1]), x2: x(ref[1]), y1: 4 + i * 0, y2: H - 22, stroke: 'var(--muted)', 'stroke-width': 1.5, 'stroke-dasharray': '6 4'}}, svg);
    el('text', {{x: x(ref[1]) + (ref[2] === 'end' ? -5 : 5), y: 12, 'text-anchor': ref[2] === 'end' ? 'end' : 'start'}}, svg, ref[0]);
  }});
}}

bars('chart-strength', DATA.strategies.map(s => [s.name, s.b_value, s.name + ', ' + s.status]), {{
  max: 100, step: 20, format: v => v.toFixed(2), label: 'Mean shots per strategy',
  refs: [['baseline ' + DATA.reference.baseline.toFixed(2), DATA.reference.baseline, 'start'], ['best kept ' + DATA.reference.best.toFixed(2), DATA.reference.best, 'end']],
}});
const signed = v => (v >= 0 ? '+' : '') + v.toFixed(2);
bars('chart-learn-bot', DATA.learning.filter(r => r.chart === 'bot').map(r => [r.opponent, r.bot_value, r.opponent + ': ' + r.habit]),
  {{max: 2.5, step: 0.5, format: signed, width: 480, left: 80, label: 'Bot shots saved per opponent'}});
bars('chart-learn-opp', DATA.learning.filter(r => r.chart === 'opp').map(r => [r.opponent, r.opp_value, r.opponent + ': ' + r.habit]),
  {{max: 7, step: 1, format: signed, width: 480, left: 80, label: 'Extra opponent shots per opponent'}});

// Line chart with a crosshair.
(function course() {{
  const c = DATA.course, W = 720, H = 300, left = 44, right = 150, top = 14, bottom = 40;
  const svg = el('svg', {{viewBox: `0 0 ${{W}} ${{H}}`, role: 'img', 'aria-label': 'Gain against the switcher by block of games'}}, document.getElementById('chart-course'));
  const lo = -1, hi = 2.5, n = c.blocks.length;
  const x = i => left + i / (n - 1) * (W - left - right), y = v => top + (hi - v) / (hi - lo) * (H - top - bottom);
  for (let t = lo; t <= hi + 1e-9; t += 0.5) {{
    el('line', {{x1: left, x2: W - right, y1: y(t), y2: y(t), stroke: t === 0 ? 'var(--axis)' : 'var(--grid)', 'stroke-width': 1}}, svg);
    el('text', {{x: left - 6, y: y(t) + 4, 'text-anchor': 'end'}}, svg, signed(t).replace('.00', '.0').replace(/0$/, ''));
  }}
  c.blocks.forEach((b, i) => el('text', {{x: x(i), y: H - 22, 'text-anchor': 'middle'}}, svg, b));
  el('text', {{x: (left + W - right) / 2, y: H - 4, 'text-anchor': 'middle'}}, svg, 'games of the series');
  const sx = (x(4) + x(5)) / 2;
  el('line', {{x1: sx, x2: sx, y1: top, y2: H - bottom, stroke: 'var(--muted)', 'stroke-width': 1.5, 'stroke-dasharray': '6 4'}}, svg);
  el('text', {{x: sx - 5, y: top + 10, 'text-anchor': 'end'}}, svg, 'the habit changes');
  const series = [['before turn 007', c.before, 'var(--series-2)'], ['with the change test', c.after, 'var(--series-1)']];
  for (const [name, values, color] of series) {{
    el('path', {{d: values.map((v, i) => (i ? 'L' : 'M') + x(i) + ',' + y(v)).join(' '), fill: 'none', stroke: color, 'stroke-width': 2, 'stroke-linejoin': 'round', 'stroke-linecap': 'round'}}, svg);
    const last = values[n - 1];
    el('circle', {{cx: x(n - 1), cy: y(last), r: 4, fill: color, stroke: 'var(--surface)', 'stroke-width': 2}}, svg);
    el('text', {{x: x(n - 1) + 9, y: y(last) + 4, class: 'strong'}}, svg, signed(last) + '  ' + name);
  }}
  const hair = el('line', {{y1: top, y2: H - bottom, stroke: 'var(--axis)', 'stroke-width': 1, visibility: 'hidden'}}, svg);
  const hit = el('rect', {{x: left - 10, y: top, width: W - left - right + 20, height: H - top - bottom, fill: 'transparent'}}, svg);
  hit.addEventListener('pointermove', e => {{
    const box = svg.getBoundingClientRect(), px = (e.clientX - box.left) / box.width * W;
    const i = Math.max(0, Math.min(n - 1, Math.round((px - left) / (W - left - right) * (n - 1))));
    hair.setAttribute('x1', x(i)); hair.setAttribute('x2', x(i)); hair.setAttribute('visibility', 'visible');
    showTip(e, [['games ' + c.blocks[i], '', null], [signed(c.after[i]), 'with the change test', 'var(--series-1)'], [signed(c.before[i]), 'before turn 007', 'var(--series-2)']]);
  }});
  hit.addEventListener('pointerleave', () => {{ hair.setAttribute('visibility', 'hidden'); hideTip(); }});
}})();
</script>
</body>
</html>
"""
(HERE / "index.html").write_text(page)
print("wrote", HERE / "index.html", len(page), "bytes")
