// Tests of the session-start hook's step lookup:
// `node --test .claude/helpers/current-step.test.cjs`.
const test = require('node:test');
const assert = require('node:assert');
const { firstPhase, firstOpenStep, report, firstOpenDesignStep, designReport } = require('./current-step.cjs');

const SUMMARY = [
  '# Summary',
  '',
  '- [Development](dev/README.md)',
  '  - [Implementation plan](dev/plan/index.md)',
  '    - [Phase 18: workflow](dev/plan/phase-18.md)',
  '    - [Phase 10: content requests](dev/plan/phase-10.md)',
  '  - [Finished phases](dev/done/index.md)',
].join('\n');

const PHASE = [
  '# Phase 18: workflow',
  '',
  '- [x] 18D1: **Done.** Text',
  '  more text.',
  '- [ ] 18D3: **The sandbox.** First line',
  '  second line.',
  '',
  '  A note: halfway, the settings are written.',
  '- [ ] 18D4: **Hooks.**',
  '',
  '- [ ] **Design check** (…).',
].join('\n');

test('the first phase of the plan', () => {
  assert.deepStrictEqual(firstPhase(SUMMARY), { title: 'Phase 18: workflow', file: 'dev/plan/phase-18.md' });
});

test('a plan without phases, and no plan', () => {
  const empty = SUMMARY.replace(/^    - \[Phase.*\n/gm, '');
  assert.match(firstPhase(empty), /lists no phase/);
  assert.match(firstPhase('# Book\n- [Intro](intro.md)'), /no "Implementation plan"/);
});

test('the first open step, with its note after a blank line', () => {
  const step = firstOpenStep(PHASE);
  assert.strictEqual(step.part, null);
  assert.strictEqual(step.text, [
    '- [ ] 18D3: **The sandbox.** First line',
    '  second line.',
    '',
    '  A note: halfway, the settings are written.',
  ].join('\n'));
});

test('a split step with an open part', () => {
  const split = [
    '- [x] 10I1: **Done.**',
    '- [ ] 10I2: **Split.** Two parts.',
    '    - [x] 10I5: **First part.**',
    '    - [ ] 10I6: **Second part.** Text',
    '      more.',
    '- [ ] 10I3: **Next.**',
  ].join('\n');
  const step = firstOpenStep(split);
  assert.strictEqual(step.part, '- [ ] 10I6: **Second part.** Text');
  assert.ok(step.text.startsWith('- [ ] 10I2'));
  assert.ok(step.text.endsWith('      more.'));
});

test('all steps ticked', () => {
  assert.strictEqual(firstOpenStep('- [x] 1: a\n- [x] 2: b\n'), null);
  assert.match(report(SUMMARY, () => '- [x] 1: a\n', ''), /Every step of this phase is ticked/);
});

test('the report names the step and the changes', () => {
  const out = report(SUMMARY, (f) => (f === 'dev/plan/phase-18.md' ? PHASE : null), ' M doc/dev/claude.md\n');
  assert.match(out, /^\[current step\] Phase 18: workflow \(doc\/dev\/plan\/phase-18\.md\)\./);
  assert.match(out, /18D3: \*\*The sandbox\.\*\*/);
  assert.match(out, /A note: halfway/);
  assert.doesNotMatch(out, /18D4/);
  assert.match(out, / M doc\/dev\/claude\.md/);
});

test('tracked changes come before untracked files, also past the cut-off', () => {
  const untracked = Array.from({ length: 20 }, (_, i) => `?? new-${i}.txt`);
  const status = [untracked[0], ' M src/a.rs', ...untracked.slice(1), 'A  src/b.rs', ''].join('\n');
  const out = report(SUMMARY, () => PHASE, status).split('\n');
  const first = out.findIndex((l) => l.startsWith('Uncommitted changes'));
  assert.deepStrictEqual(out.slice(first + 1, first + 4), [' M src/a.rs', 'A  src/b.rs', '?? new-0.txt']);
  assert.ok(out.includes('… and 7 more'));
});

test('the first open design step skips implementation steps and ticked ones', () => {
  const phase = [
    '- [x] 10D1: **Done.**',
    '- [ ] 10I2: **Code.**',
    '- [ ] 10I3: **Split.**',
    '    - [ ] 10D4: **A design part.** Text',
    '      more.',
    '- [ ] 10D5: **Later.**',
  ].join('\n');
  assert.strictEqual(firstOpenDesignStep(phase), '    - [ ] 10D4: **A design part.** Text\n      more.');
  assert.strictEqual(firstOpenDesignStep('- [ ] 10I1: **Code.**\n- [ ] **Design check** (…).'), null);
});

test('an open Design steps item is a design step, a ticked one is not', () => {
  const open = '- [ ] **Design steps** (…).\n\nPoints:\n\n- **A point.**\n- [ ] **Design check** (…).';
  assert.strictEqual(firstOpenDesignStep(open), '- [ ] **Design steps** (…).');
  assert.strictEqual(firstOpenDesignStep('- [x] **Design steps** (…).\n- [ ] 10D2: **Next.**'), '- [ ] 10D2: **Next.**');
});

test('--design searches the phases in the plan\'s order', () => {
  const phases = {
    'dev/plan/phase-18.md': '- [x] 18D1: **Done.**\n- [ ] 18I1: **Code.**\n',
    'dev/plan/phase-10.md': '- [ ] 10D2: **Next design.** Text\n\n  A note.\n- [ ] 10D3: **After.**\n',
  };
  const out = designReport(SUMMARY, (f) => phases[f] ?? null);
  assert.match(out, /^\[design step\] Phase 10: content requests \(doc\/dev\/plan\/phase-10\.md\)\./);
  assert.match(out, /10D2: \*\*Next design\.\*\* Text\n\n  A note\./);
  assert.doesNotMatch(out, /10D3/);
  assert.match(designReport(SUMMARY, () => '- [x] 1D1: a\n'), /No open design step/);
  assert.match(designReport(SUMMARY, () => null), /Not found: doc\/dev\/plan\/phase-18\.md is missing/);
  assert.match(designReport(null, () => null), /Not found: doc\/SUMMARY\.md is missing/);
});

test('a broken or missing file says to look the step up by hand', () => {
  assert.match(report(null, () => null, ''), /Not found: doc\/SUMMARY\.md is missing/);
  assert.match(report('garbage', () => null, ''), /Not found: no "Implementation plan"/);
  assert.match(report(SUMMARY, () => null, ''), /Not found: doc\/dev\/plan\/phase-18\.md is missing/);
  assert.match(report(SUMMARY, () => null, null), /git status failed/);
});
