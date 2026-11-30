#!/usr/bin/env node
// SessionStart hook: tells a fresh session where the work stands
// (*Work sessions* in doc/dev/claude.md). Prints the first phase of the
// plan's list in doc/SUMMARY.md, its first open step with all of the step's
// text, and the uncommitted changes. Whatever it prints is added to the
// session's context. It never fails the session: when it can't find the
// step, it says so. With `--design` (`/design`) it prints the plan's first
// open design step instead, searching the phases in the list's order.
const fs = require('fs');
const path = require('path');
const { execFileSync } = require('child_process');

const PLAN_ENTRY = /^\s*- \[Implementation plan\]\(dev\/plan\/index\.md\)\s*$/;
const PHASE_ENTRY = /^\s+- \[([^\]]+)\]\((dev\/plan\/[^)]+\.md)\)\s*$/;
const OPEN_BOX = /^(\s*)- \[ \] /;
const MAX_STEP_LINES = 60;

// A design step, or the unnumbered *Design steps* item that plans them.
const OPEN_DESIGN_BOX = /^\s*- \[ \] (\d+D\d+: |\*\*Design steps\*\* )/;

// The phases of the plan's list, in its order: [{ title, file }] with
// `file` relative to doc/, or an error string.
function planPhases(summary) {
  const lines = summary.split('\n');
  const start = lines.findIndex((l) => PLAN_ENTRY.test(l));
  if (start < 0) return 'no "Implementation plan" entry in doc/SUMMARY.md';
  const phases = [];
  for (let i = start + 1; i < lines.length; i++) {
    const m = PHASE_ENTRY.exec(lines[i]);
    if (!m) break;
    phases.push({ title: m[1], file: m[2] });
  }
  if (phases.length === 0) return 'the plan in doc/SUMMARY.md lists no phase';
  return phases;
}

// The first phase of the plan's list: { title, file }, or an error string.
function firstPhase(summary) {
  const phases = planPhases(summary);
  return typeof phases === 'string' ? phases : phases[0];
}

// The lines of the item that starts at `start`: its own line, the indented
// lines after it, and blank lines followed by more indented lines.
function itemLines(lines, start) {
  const indent = OPEN_BOX.exec(lines[start])[1].length;
  const deeper = (l) => l.length - l.trimStart().length > indent;
  let end = start + 1;
  while (end < lines.length) {
    const l = lines[end];
    if (l.trim() === '') {
      let k = end;
      while (k < lines.length && lines[k].trim() === '') k++;
      if (k < lines.length && deeper(lines[k])) { end = k; continue; }
      break;
    }
    if (!deeper(l)) break;
    end++;
  }
  return lines.slice(start, end);
}

// The first open step of a phase file: { text, part } with `part` the first
// open nested part of a split step (or null), or null when all are ticked.
function firstOpenStep(phase) {
  const lines = phase.split('\n');
  const start = lines.findIndex((l) => /^- \[ \] /.test(l));
  if (start < 0) return null;
  const item = itemLines(lines, start);
  const partAt = item.findIndex((l, i) => i > 0 && OPEN_BOX.test(l));
  return {
    text: item.join('\n'),
    part: partAt < 0 ? null : item[partAt].trim(),
  };
}

// The first open design step of a phase file (a part of a split step
// included), with all of its text, or null.
function firstOpenDesignStep(phase) {
  const lines = phase.split('\n');
  const start = lines.findIndex((l) => OPEN_DESIGN_BOX.test(l));
  return start < 0 ? null : itemLines(lines, start).join('\n');
}

// What `--design` prints (*Designing a step* in doc/dev/procedures/design.md):
// the first open design step of the plan, in the order of its list.
function designReport(summary, readPhase) {
  const lookUp = (why) => [
    `[design step] Not found: ${why}.`,
    'Look it up by hand: the first open design step (XDn) of the phases in the plan\'s list in doc/SUMMARY.md, in its order.',
  ].join('\n');
  if (summary === null) return lookUp('doc/SUMMARY.md is missing');
  const phases = planPhases(summary);
  if (typeof phases === 'string') return lookUp(phases);
  for (const phase of phases) {
    const text = readPhase(phase.file);
    if (text === null) return lookUp(`doc/${phase.file} is missing`);
    const step = firstOpenDesignStep(text);
    if (step === null) continue;
    const lines = step.split('\n');
    const out = [`[design step] ${phase.title} (doc/${phase.file}).`, 'First open design step, with its notes:'];
    out.push(...lines.slice(0, MAX_STEP_LINES));
    if (lines.length > MAX_STEP_LINES) out.push(`… (${lines.length - MAX_STEP_LINES} more lines in the phase file)`);
    return out.join('\n');
  }
  return '[design step] No open design step in any phase of the plan.';
}

// The text the hook prints, from the files' contents (null when missing)
// and the output of `git status --porcelain` (null when git failed).
function report(summary, readPhase, status) {
  const out = [];
  const lookUp = (why) => {
    out.push(`[current step] Not found: ${why}.`);
    out.push('Look it up by hand: the first open step of the first phase in the plan\'s list in doc/SUMMARY.md.');
  };
  if (summary === null) {
    lookUp('doc/SUMMARY.md is missing');
  } else {
    const phase = firstPhase(summary);
    if (typeof phase === 'string') {
      lookUp(phase);
    } else {
      const text = readPhase(phase.file);
      if (text === null) {
        lookUp(`doc/${phase.file} is missing`);
      } else {
        const step = firstOpenStep(text);
        out.push(`[current step] ${phase.title} (doc/${phase.file}).`);
        if (step === null) {
          out.push('Every step of this phase is ticked: its wrap-up is done, so the phase should move to doc/dev/done/.');
        } else {
          if (step.part) out.push(`Open part of a split step: ${step.part}`);
          out.push('First open step, with its notes:');
          const lines = step.text.split('\n');
          out.push(...lines.slice(0, MAX_STEP_LINES));
          if (lines.length > MAX_STEP_LINES) out.push(`… (${lines.length - MAX_STEP_LINES} more lines in the phase file)`);
        }
      }
    }
  }
  if (status === null) {
    out.push('Uncommitted changes: git status failed.');
  } else {
    // Tracked changes first, then untracked files (`??`), each in git's
    // order, so that untracked files can't push a step's own changes past
    // the cut-off.
    const lines = status.split('\n').filter((l) => l.trim() !== '');
    const untracked = (l) => l.startsWith('??');
    const changed = [...lines.filter((l) => !untracked(l)), ...lines.filter(untracked)];
    if (changed.length === 0) {
      out.push('No uncommitted changes.');
    } else {
      out.push(`Uncommitted changes (a step cut off halfway, or the user's own work; leave the user's alone):`);
      out.push(...changed.slice(0, 15));
      if (changed.length > 15) out.push(`… and ${changed.length - 15} more`);
    }
  }
  out.push('Read doc/dev/claude.md before starting; of the rest of the phase file, what the step builds on.');
  return out.join('\n');
}

function main() {
  const root = process.env.CLAUDE_PROJECT_DIR || process.cwd();
  const read = (p) => { try { return fs.readFileSync(p, 'utf8'); } catch { return null; } };
  const doc = path.join(root, 'doc');
  if (process.argv.includes('--design')) {
    process.stdout.write(designReport(read(path.join(doc, 'SUMMARY.md')), (f) => read(path.join(doc, f))) + '\n');
    return;
  }
  let status = null;
  try {
    status = execFileSync('git', ['status', '--porcelain'], { cwd: root, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] });
  } catch { /* reported as failed */ }
  process.stdout.write(report(read(path.join(doc, 'SUMMARY.md')), (f) => read(path.join(doc, f)), status) + '\n');
}

if (require.main === module) {
  try { main(); } catch (e) { process.stdout.write(`[current step] The hook failed (${e.message}); look the step up by hand.\n`); }
}

module.exports = { firstPhase, firstOpenStep, report, firstOpenDesignStep, designReport };
