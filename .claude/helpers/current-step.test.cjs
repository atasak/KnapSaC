// Tests of the session-start hook's step lookup:
// `node --test .claude/helpers/current-step.test.cjs`.
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { execFileSync, spawnSync } = require('node:child_process');
const {
  planPhases, firstPhase, firstOpenStep, report, firstOpenDesignStep, designReport, gitStatus,
  withoutPlaceholders, isPlaceholder,
} = require('./current-step.cjs');

// Git, also when the hook runs it, must not use the user's settings or a
// repository from the environment.
for (const name of Object.keys(process.env)) {
  if (name.startsWith('GIT_')) delete process.env[name];
}
process.env.GIT_CONFIG_GLOBAL = os.devNull;
process.env.GIT_CONFIG_NOSYSTEM = '1';
process.env.LC_ALL = 'C';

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

test('a finished phase: the wrap-up and all steps are ticked', () => {
  const phase = '- [x] 18I1: **Split.**\n    - [x] 18I2: **Part.**\n\n- [x] **Wrap-up** (…).\n';
  assert.strictEqual(firstOpenStep(phase), null);
  assert.match(report(SUMMARY, () => phase, ''), /Every step of this phase is ticked/);
});

const WRAPPED_UP = '\n- [x] **Wrap-up** (…).\n';
const NOT_FINISHED = {
  'an empty file': '',
  'a file without checkboxes': '# Phase 18: workflow\n',
  'an open step with another bullet': '* [ ] 1I1: **Step.**\n',
  'an open step with another bullet, before a ticked wrap-up': '* [ ] 1I1: **Step.**\n' + WRAPPED_UP,
  'an open step in a numbered list': '1. [ ] 1I1: **Step.**\n' + WRAPPED_UP,
  'a ticked step with an open part': '- [x] 1I1: **Split.**\n    - [ ] 1I2: **Part.**\n',
  'a ticked step with an open part, before a ticked wrap-up': '- [x] 1I1: **Split.**\n    - [ ] 1I2: **Part.**\n' + WRAPPED_UP,
  'a ticked wrap-up with an open part': '- [x] **Wrap-up** (…).\n    - [ ] 1I2: **Part.**\n',
  'no wrap-up': '- [x] 1I1: **Step.**\n- [x] **All checks** (…).\n',
  'a wrap-up that is only mentioned': '- [x] 1I1: **Step.** After it:\n  **Wrap-up**.\n',
};
for (const [name, phase] of Object.entries(NOT_FINISHED)) {
  test(`not a finished phase: ${name}`, () => {
    const out = report(SUMMARY, () => phase, '');
    assert.doesNotMatch(out, /Every step of this phase is ticked/);
    assert.match(out, /Not found: doc\/dev\/plan\/phase-18\.md was not understood/);
    assert.match(out, /Look it up by hand/);
  });
}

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
  assert.strictEqual(firstOpenDesignStep('- [ ] **Design steps** (…).'), '- [ ] **Design steps** (…).');
  assert.strictEqual(firstOpenDesignStep('- [x] **Design steps** (…).\n\nPoints:\n\n- [ ] 10D2: **Next.**'), '- [ ] 10D2: **Next.**');
});

const POINTS = [
  '- [ ] **Design steps** (…).',
  '',
  'Points:',
  '',
  '- **A point.** Text',
  '  more text.',
  '- **Another point.**',
  '',
  'A last paragraph.',
].join('\n');
for (const next of ['- [ ] **Design check** (…).', '- [x] 18D1: **Done.**', '* [ ] 18D1: **Other bullet.**']) {
  test(`Design steps includes its points, up to the next checkbox: ${next}`, () => {
    const phase = `# Phase 18: workflow\n\n${POINTS}\n\n${next}\n  Its text.\n`;
    assert.strictEqual(firstOpenDesignStep(phase), POINTS);
    assert.deepStrictEqual(firstOpenStep(phase), { text: POINTS, part: null });
    for (const out of [designReport(SUMMARY, () => phase), report(SUMMARY, () => phase, '')]) {
      assert.ok(out.includes(`\n${POINTS}`));
      assert.doesNotMatch(out, /Its text/);
    }
  });
}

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

// Placeholders. Making a device file needs privileges, so these tests use the
// type of an existing one.
const DEVICE = fs.lstatSync('/dev/null');

// A file system in which only the files in `devices` are device files, and
// the others are as they are on disk.
function withDevices(devices) {
  return {
    ...fs,
    lstatSync: (file) => (devices.includes(path.normalize(String(file))) ? DEVICE : fs.lstatSync(file)),
  };
}

// A new directory outside every repository, removed after the test.
function newDirectory(t) {
  const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'knapsac-')));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const root = spawnSync('git', ['-C', dir, 'rev-parse', '--show-toplevel'], { encoding: 'utf8' });
  assert.notStrictEqual(root.status, 0, `${dir} is inside the repository ${root.stdout}`);
  assert.match(root.stderr, /not a git repository/);
  return dir;
}

// Stops the test unless Git finds the test's own repository.
function checkRoot(dir, repository) {
  const root = execFileSync('git', ['-C', dir, 'rev-parse', '--show-toplevel'], { encoding: 'utf8' });
  assert.strictEqual(root, `${repository}\n`);
}

function newRepository(t) {
  const dir = newDirectory(t);
  execFileSync('git', ['-C', dir, 'init', '--quiet'], { stdio: 'pipe' });
  checkRoot(dir, dir);
  return dir;
}

test('a device file is a placeholder, other files are not', (t) => {
  const dir = newDirectory(t);
  const file = path.join(dir, '.mcp.json');
  fs.writeFileSync(file, '');
  fs.symlinkSync('/dev/null', path.join(dir, 'link'));
  fs.mkdirSync(path.join(dir, 'empty'));
  assert.strictEqual(isPlaceholder(Buffer.from('/dev/null')), true);
  assert.strictEqual(isPlaceholder(Buffer.from(file)), false);
  assert.strictEqual(isPlaceholder(Buffer.from(path.join(dir, 'link'))), false);
  assert.strictEqual(isPlaceholder(Buffer.from(path.join(dir, 'empty'))), false);
});

test('a file or directory that cannot be read is not a placeholder', (t) => {
  const dir = Buffer.from(newDirectory(t));
  const fail = () => { throw new Error('EACCES'); };
  assert.strictEqual(isPlaceholder(Buffer.from(`${dir}/missing`)), false);
  assert.strictEqual(isPlaceholder(dir, { ...fs, lstatSync: fail }), false);
  assert.strictEqual(isPlaceholder(dir, { ...fs, readdirSync: fail }), false);
});

test('only untracked placeholders are left out', () => {
  const status = ' T .mcp.json\nA  new.rs\n?? .bashrc\n';
  const left = withoutPlaceholders(status, '/repo', { ...fs, lstatSync: () => DEVICE });
  assert.deepStrictEqual(left.split('\n').filter(Boolean), [' T .mcp.json', 'A  new.rs']);
  assert.match(report(SUMMARY, () => PHASE, withoutPlaceholders('?? .bashrc\n', '/repo', { ...fs, lstatSync: () => DEVICE })), /No uncommitted changes/);
});

test('escapes in Git\'s quoted paths are decoded, and unknown ones keep the file', () => {
  const seen = [];
  const files = { ...fs, lstatSync: (file) => { seen.push(Buffer.from(file).toString('latin1')); return DEVICE; } };
  const decoded = '?? "\\a\\b\\t\\n\\v\\f\\r\\"\\\\ \\377"\n';
  assert.strictEqual(withoutPlaceholders(decoded, '/repo', files).trim(), '');
  assert.deepStrictEqual(seen, ['/repo/\x07\b\t\n\v\f\r"\\ \xff']);
  for (const line of ['?? "\\x"', '?? "not closed', '?? "']) {
    assert.strictEqual(withoutPlaceholders(line, '/repo', files), line);
  }
  assert.strictEqual(seen.length, 1);
});

test('real Git output: special characters, directories and a subdirectory', (t) => {
  const repository = newRepository(t);
  const names = ['.mcp.json', 'with space', 'quote"back\\slash', 'new\nline', 'tab\t', 'é', '"quoted"', 'a -> b'];
  for (const name of names) fs.writeFileSync(path.join(repository, name), '');
  fs.mkdirSync(path.join(repository, 'new', 'deeper'), { recursive: true });
  const inNew = ['new/one', 'new/deeper/é two'];
  for (const name of inNew) fs.writeFileSync(path.join(repository, name), '');
  const shown = (devices, dir = repository) => {
    checkRoot(dir, repository);
    const files = withDevices(devices.map((name) => path.join(repository, name)));
    return gitStatus(dir, files).split('\n').filter(Boolean);
  };

  // Without device files, every real file is shown as Git shows it.
  checkRoot(repository, repository);
  const all = execFileSync('git', ['status', '--porcelain'], { cwd: repository, encoding: 'utf8' }).split('\n').filter(Boolean);
  assert.strictEqual(all.length, names.length + 1);
  assert.ok(all.includes('?? .mcp.json'));
  assert.ok(all.includes('?? new/'));
  assert.deepStrictEqual(shown([]), all);

  // Each name can be a device file, and then only that line disappears.
  const removed = names.map((name) => {
    const left = shown([name]);
    assert.strictEqual(left.length, all.length - 1, name);
    return all.find((line) => !left.includes(line));
  });
  assert.strictEqual(new Set(removed).size, names.length);
  assert.deepStrictEqual(shown(names), ['?? new/']);

  // A directory is only left out if it contains nothing but device files.
  assert.deepStrictEqual(shown([...names, 'new/one']), ['?? new/']);
  assert.deepStrictEqual(shown([...names, 'new/deeper/é two']), ['?? new/']);
  assert.deepStrictEqual(shown([...names, ...inNew]), []);

  // Git's paths start at the repository's root, not at the project.
  fs.writeFileSync(path.join(repository, 'new', '.mcp.json'), '');
  assert.ok(shown(['new/.mcp.json'], path.join(repository, 'new')).includes('?? .mcp.json'));
});

test('the hook itself shows a real .mcp.json, and the points with and without --design', (t) => {
  const repository = newRepository(t);
  fs.mkdirSync(path.join(repository, 'doc', 'dev', 'plan'), { recursive: true });
  fs.writeFileSync(path.join(repository, 'doc', 'SUMMARY.md'), SUMMARY);
  fs.writeFileSync(path.join(repository, 'doc', 'dev', 'plan', 'phase-18.md'), `${POINTS}\n\n- [ ] **Design check** (…).\n`);
  fs.writeFileSync(path.join(repository, '.mcp.json'), '{}');
  const run = (...args) => {
    checkRoot(repository, repository);
    return execFileSync(process.execPath, [path.join(__dirname, 'current-step.cjs'), ...args], {
      cwd: repository, encoding: 'utf8', env: { ...process.env, CLAUDE_PROJECT_DIR: repository },
    });
  };
  const out = run();
  assert.ok(out.includes(`\n${POINTS}\n`));
  assert.match(out, /^\?\? \.mcp\.json$/m);
  assert.match(out, /^\?\? doc\/$/m);
  assert.ok(run('--design').includes(`\n${POINTS}\n`));
});

// The format of the real files (*Writing steps* in doc/dev/plan/index.md).
// These tests do not depend on the current step, or on which steps are ticked.
const DOC = path.join(__dirname, '..', '..', 'doc');
const BOX = /^(\s*- \[)[ x](\] )/;
// Anything that looks like a checkbox, also if its format is wrong.
const LIKE_BOX = /^[\s>]*([-*+]|\d+[.)])\s*\[[ xX]?\](?!\()/;
const STEP = /^\s*- \[[ x]\] \d+[DI]\d+: \*\*[^*]+\*\* \([^)]/;
const ITEM = /^- \[[ x]\] \*\*(Design steps\*\* \(\*Steps and phases\*|(Design check|Full review|All checks|Wrap-up)\*\* \(\*Procedures\*) in doc\/dev\/claude\.md\)\.$/;

// The format errors in a phase file.
function formatErrors(phase) {
  const lines = phase.split('\n');
  const errors = [];
  const boxes = lines.flatMap((l, i) => (LIKE_BOX.test(l) ? [i] : []));
  let ticked = null;
  for (const i of boxes) {
    const line = lines[i];
    // A long title can continue on the next line.
    const text = `${line} ${(lines[i + 1] ?? '').trim()}`;
    if (!BOX.test(line) || !(STEP.test(text) || ITEM.test(line))) errors.push(`wrong format: ${line}`);
    const indent = line.length - line.trimStart().length;
    if (ticked !== null && indent > ticked && line.includes('[ ]')) errors.push(`open part of a ticked step: ${line}`);
    if (ticked === null || indent <= ticked) ticked = line.includes('[x]') ? indent : null;
    for (let k = i + 1; k < lines.length && lines[k].trim() !== '' && !LIKE_BOX.test(lines[k]); k++) {
      if (!/^\s/.test(lines[k])) errors.push(`not indented: ${lines[k]}`);
    }
  }
  const wrapUps = boxes.filter((i) => /^- \[[ x]\] \*\*Wrap-up\*\*/.test(lines[i]));
  if (wrapUps.length !== 1 || wrapUps[0] !== boxes.at(-1)) errors.push('not exactly one wrap-up, at the end');
  return errors;
}

// The plan's phase files, which are in SUMMARY.md until their phase is finished.
function realPhases() {
  const phases = planPhases(fs.readFileSync(path.join(DOC, 'SUMMARY.md'), 'utf8'));
  if (phases === 'the plan in doc/SUMMARY.md lists no phase') return [];
  assert.ok(Array.isArray(phases), phases);
  return phases;
}

test('the format check finds errors', () => {
  const wrapUp = '- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).';
  const good = [
    '- [x] 1I1: **Step** (stands alone).',
    '- [ ] 1I2: **A long',
    '  title** (after 1I1). Text.',
    '    - [x] 1I3: **Part** (after 1I1). Text.',
    '    - [ ] 1I4: **Part** (after 1I3). Text.',
    '',
    'A paragraph with a [link](x.md).',
    '',
    '- [A link](x.md)',
    '',
    wrapUp,
  ].join('\n');
  assert.deepStrictEqual(formatErrors(good), []);
  for (const [step, error] of [
    ['* [ ] 1I1: **Step** (stands alone).', 'wrong format'],
    ['- [X] 1I1: **Step** (stands alone).', 'wrong format'],
    ['- [] 1I1: **Step** (stands alone).', 'wrong format'],
    ['- [ ] 1X1: **Step** (stands alone).', 'wrong format'],
    ['- [ ] 1I1: **Step**. No dependencies.', 'wrong format'],
    ['- [ ] **Wrap up** (*Procedures* in doc/dev/claude.md).', 'wrong format'],
    ['- [x] 1I1: **Step** (stands alone).\n    - [ ] 1I2: **Part** (stands alone).', 'open part of a ticked step'],
    ['- [ ] 1I1: **Step** (stands alone). Text\nmore text.', 'not indented'],
    [wrapUp, 'not exactly one wrap-up'],
  ]) {
    const errors = formatErrors(`${step}\n\n${wrapUp}`);
    assert.ok(errors.some((e) => e.startsWith(error)), `${step}: ${errors}`);
  }
  assert.strictEqual(formatErrors('').length, 1);
});

test('the real SUMMARY.md lists every phase file of the plan', () => {
  const listed = realPhases().map((phase) => phase.file);
  const files = fs.readdirSync(path.join(DOC, 'dev', 'plan')).filter((name) => /^phase-.*\.md$/.test(name));
  assert.deepStrictEqual([...listed].sort(), files.map((name) => `dev/plan/${name}`).sort());
});

test('the real phase files have the right format', () => {
  for (const { file } of realPhases()) {
    assert.deepStrictEqual(formatErrors(fs.readFileSync(path.join(DOC, file), 'utf8')), [], file);
  }
});

test('the hook understands the real phase files, whichever steps are ticked', () => {
  for (const { title, file } of realPhases()) {
    const lines = fs.readFileSync(path.join(DOC, file), 'utf8').split('\n');
    const tickedBefore = (n) => lines.map((l, i) => l.replace(BOX, `$1${i < n ? 'x' : ' '}$2`));
    const summary = `  - [Implementation plan](dev/plan/index.md)\n    - [${title}](${file})\n`;
    const boxes = lines.flatMap((l, i) => (BOX.test(l) ? [i] : []));
    for (const [k, box] of boxes.entries()) {
      if (/^\s/.test(lines[box])) continue;
      const phase = tickedBefore(box);
      const step = firstOpenStep(phase.join('\n'));
      assert.strictEqual(step.text.split('\n')[0], phase[box], file);
      if (phase[box].includes('**Design steps**')) {
        const points = phase.slice(box, boxes[k + 1]).join('\n').trimEnd();
        assert.strictEqual(step.text, points, file);
        assert.strictEqual(firstOpenDesignStep(phase.join('\n')), points, file);
      }
    }
    const finished = report(summary, () => tickedBefore(lines.length).join('\n'), '');
    assert.match(finished, /Every step of this phase is ticked/, file);
  }
});
