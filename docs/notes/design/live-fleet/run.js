/* One sample run. Both views render this and nothing else. Times are seconds. */
const RUN = (() => {
  const goal = 'Let shoppers buy without making an account. They should still get an email and be able to find their order again.';
  const title = 'Guest checkout';
  const length = 92;
  const parts = [
    { id: 'cart', name: 'Guest cart', short: 'Cart', end: 'A cart stays without an account.' },
    { id: 'form', name: 'Checkout form', short: 'Form', end: 'Email and address, no password.' },
    { id: 'pay', name: 'Payment', short: 'Payment', end: 'A guest can pay, once.' },
    { id: 'mail', name: 'Confirmation email', short: 'Email', end: 'Order number and a private link.' },
    { id: 'find', name: 'Find my order', short: 'Find', end: 'The order reopens without signing in.' },
    { id: 'acct', name: 'Account later', short: 'Account', end: 'A password is offered after buying, never required.' },
  ];
  const harness = { orch: 'Claude Code', 'worker-1': 'Claude Code', 'worker-2': 'codex', 'worker-3': 'opencode', 'worker-4': 'Claude Code', 'worker-5': 'codex', 'worker-6': 'Claude Code', 'worker-7': 'opencode', 'worker-8': 'codex', 'worker-9': 'Claude Code', 'worker-10': 'codex' };

  const task = (id, part, short, name, files) => ({ id, part, short, name, files });
  const tasks = [
    task(1, 'cart', 'Cart', "Keep a guest's cart", ['cart/store.ts']),
    task(2, 'form', 'Form', 'Email and address form', ['checkout/Form.tsx', 'models/order.ts']),
    task(3, 'pay', 'Guest pay path', 'Separate guest payment path', ['pay/guest.ts']),
    task(4, 'mail', 'Email', 'Send the confirmation email', ['mail/confirm.ts']),
    task(5, 'find', 'Lookup', 'Order lookup page', ['orders/lookup.tsx']),
    task(6, 'acct', 'Copy orders', 'Copy the order into a new account', ['accounts/copy.ts']),
    task(7, 'cart', 'Reload', 'Cart survives a reload', ['cart/persist.ts']),
    task(8, 'pay', 'Webhooks', 'Record bank webhooks', ['pay/webhooks.ts']),
  ];

  const E = [];
  const moments = [
    [0, 'Goal', 'You state the goal. orch proposes a split. Only you can approve it.'],
    [5, 'Claims', 'Workers choose tasks and tell every seat what they will do.'],
    [19, 'Better split', 'worker-3 sees a simpler way and changes the split.'],
    [29, 'Same file', 'Two workers need one file. They settle it between themselves.'],
    [37, 'Question', 'worker-5 asks worker-1 and changes its plan.'],
    [47, 'Teammates', 'Two workers ask for help. The fleet grows from 8 to 10.'],
    [58, 'Drift', 'orch sees a worker drift from your goal and says why.'],
    [62, 'Failed check', 'A check fails. The worker fixes it and runs it again.'],
    [70, 'Your call', 'A worker asks you something only you can settle.'],
    [80, 'Handoff', 'orch merges, checks the merged work and hands off. You land it.'],
  ].map(([t, name, say]) => ({ t, name, say }));

  const msg = (t, from, to, text, o = {}) => E.push({ t, k: 'msg', from, to, text, ...o });
  const claim = (t, who, id, text) => { E.push({ t, k: 'claim', who, task: id }); msg(t, who, 'all', text, { kind: 'backbrief', th: 'claim-' + id, task: id }); };
  const check = (t, who, id, cmd, code, commit, note) => E.push({ t, k: 'check', who, task: id, cmd, code, commit, note });
  const merge = (t, id) => E.push({ t, k: 'merge', task: id });

  msg(0.5, 'user', 'orch', goal, { th: 'goal' });
  msg(2.2, 'orch', 'user', 'A first split, six parts: cart, form, payment, email, find my order, account later. Approve the order?', { th: 'goal' });
  E.push({ t: 3.5, k: 'ask', id: 'approve' });
  msg(4, 'user', 'all', 'Approved. Build it.', { th: 'goal', answer: 'approve' });

  claim(5, 'worker-1', 1, "Claiming Keep a guest's cart. Serves: buy without an account. I will store the cart by a browser id in cart/store.ts.");
  claim(6, 'worker-2', 2, 'Claiming the form. Serves: email and address, no password. Files: checkout/Form.tsx, models/order.ts.');
  claim(7, 'worker-3', 3, 'Claiming guest payment. Serves: a guest can pay. Reading the current payment code first.');
  claim(8, 'worker-4', 4, 'Claiming the email. Serves: the shopper gets an order number. File: mail/confirm.ts.');
  claim(9, 'worker-5', 5, 'Claiming order lookup. Serves: find the order again without signing in.');
  claim(10, 'worker-6', 6, 'Claiming account later. Serves: a password offered after buying, never required.');
  claim(11, 'worker-7', 7, 'Claiming cart reload. Serves: a guest does not lose the cart. File: cart/persist.ts.');
  claim(12.2, 'worker-8', 8, 'Claiming webhooks. Serves: a guest is charged once and the order says paid.');

  msg(19, 'worker-3', 'all', 'Better split: make a shopper record with no password when the cart starts. Payment, email and lookup then run the code signed-in shoppers already use.', { th: 'split', part: 'pay' });
  msg(21.5, 'orch', 'worker-3', 'Same end state with less code to keep. Change the tasks and tell whoever is affected.', { th: 'split', part: 'pay' });
  E.push({ t: 23, k: 'drop', task: 3, who: 'worker-3' }, { t: 23, k: 'drop', task: 6, who: 'worker-3' });
  E.push({ t: 23, k: 'add', task: task(9, 'cart', 'Shopper', 'Guest shopper record', ['models/shopper.ts', 'cart/store.ts']), by: 'worker-3' });
  E.push({ t: 23, k: 'add', task: task(10, 'acct', 'Set password', 'Set a password on that record', ['accounts/password.tsx']), by: 'worker-3' });
  E.push({ t: 23, k: 'claim', who: 'worker-3', task: 9 });
  msg(23.2, 'worker-3', 'worker-6', 'Copy orders is gone. The order already belongs to the shopper record, so an account is just a password on it.', { th: 'split', part: 'acct' });
  E.push({ t: 25.5, k: 'claim', who: 'worker-6', task: 10 });
  msg(25.5, 'worker-6', 'worker-3', 'Much smaller. Taking "Set a password on that record".', { th: 'split', part: 'acct' });

  msg(29, 'worker-2', 'worker-4', 'We both need models/order.ts. I am adding contactEmail. Can I own that type and you import it?', { th: 'file', part: 'form' });
  msg(31.5, 'worker-4', 'worker-2', 'Yes. Commit it and I will build on your commit.', { th: 'file', part: 'mail' });
  msg(34, 'worker-2', 'worker-4', 'Committed 7c1d0e4. contactEmail is required and lowercased.', { th: 'file', part: 'form' });

  msg(37, 'worker-5', 'worker-1', "Does a guest's cart id survive a closed browser? My order lookup depends on it.", { th: 'link', part: 'find' });
  msg(39.5, 'worker-1', 'worker-5', 'No. The cart cookie lasts 24 hours. The order lasts much longer.', { th: 'link', part: 'find' });
  msg(41.5, 'worker-5', 'worker-4', 'So no cookie. I will sign a token into an order link. Use orderLink(order) in your email.', { th: 'link', part: 'mail' });
  E.push({ t: 41.5, k: 'rename', task: 5, name: 'Signed order link', short: 'Signed link', files: ['orders/link.ts', 'orders/lookup.tsx'] });

  check(43, 'worker-7', 7, 'npm test -- persist', 0, '3f0a91c');
  E.push({ t: 44.5, k: 'add', task: task(14, 'form', 'Address', 'Clear address errors', ['checkout/errors.ts']), by: 'worker-7' });
  claim(44.5, 'worker-7', 14, 'Cart reload is done. Claiming address errors. Serves: a guest can finish the form.');
  check(45.5, 'worker-3', 9, 'npm test -- shopper', 0, 'b72e5d0');
  merge(46, 7);
  E.push({ t: 46.5, k: 'add', task: task(11, 'pay', 'Charge', 'Charge through the current payment', ['pay/charge.ts']), by: 'worker-3' });
  claim(46.5, 'worker-3', 11, 'Claiming the charge. Serves: a guest can pay. No new path, the shopper record goes through pay/charge.ts.');
  merge(46.8, 9);

  msg(47.5, 'worker-3', 'orch', 'Payment has two halves: the charge and bank retries. Can I have a teammate for retries?', { th: 'w9', part: 'pay' });
  E.push({ t: 49, k: 'join', who: 'worker-9' });
  E.push({ t: 49, k: 'add', task: task(12, 'pay', 'Retries', 'Handle webhook retries', ['pay/queue.ts']), by: 'worker-3' });
  msg(49, 'orch', 'all', 'Added worker-9 for bank retries, as worker-3 asked.', { th: 'w9', part: 'pay' });
  claim(50.5, 'worker-9', 12, 'Claiming retries. Serves: a guest is charged once. File: pay/queue.ts.');
  msg(52, 'worker-4', 'orch', 'The email also needs a plain text version and a test inbox. A teammate would help.', { th: 'w10', part: 'mail' });
  check(53, 'worker-1', 1, 'npm test -- cart', 0, '91ad3c2');
  E.push({ t: 54, k: 'join', who: 'worker-10' });
  E.push({ t: 54, k: 'add', task: task(13, 'mail', 'Plain text', 'Plain text email and test inbox', ['mail/text.ts', 'mail/inbox.test.ts']), by: 'worker-4' });
  msg(54, 'orch', 'all', 'Added worker-10 to help worker-4 with the email.', { th: 'w10', part: 'mail' });
  claim(55.5, 'worker-10', 13, 'Claiming plain text and the test inbox. Serves: the email arrives and can be read.');
  merge(56.5, 1);
  check(57, 'worker-2', 2, 'npm test -- form', 0, '7c1d0e4');

  msg(58.5, 'orch', 'worker-6', 'You are adding a password step before payment. The goal is buying without an account, so offer it after the order is placed and let them skip it.', { th: 'drift', part: 'acct', kind: 'drift' });
  E.push({ t: 58.5, k: 'drift', who: 'worker-6' });
  msg(60.5, 'worker-6', 'orch', 'Right. Moving it to the order placed page: one field, with a skip button.', { th: 'drift', part: 'acct' });
  E.push({ t: 60.5, k: 'undrift', who: 'worker-6' });

  merge(61.2, 2);
  check(62.5, 'worker-8', 8, 'npm test -- webhooks', 1, 'c41d02e', 'A retry wrote a second payment row.');
  msg(64, 'worker-8', 'worker-9', 'My webhook test writes two payment rows on a retry. Is that yours or mine?', { th: 'dup', part: 'pay' });
  check(64.6, 'worker-7', 14, 'npm test -- errors', 0, '5be10aa');
  msg(65.5, 'worker-9', 'worker-8', "The queue is mine, the insert is yours. Key the row on the bank's event id.", { th: 'dup', part: 'pay' });
  check(66.3, 'worker-5', 5, 'npm test -- orderLink', 0, 'e08c4f7');
  check(68, 'worker-8', 8, 'npm test -- webhooks', 0, '4c1e9a2');
  merge(68.6, 14);
  check(69.2, 'worker-3', 11, 'npm test -- charge', 0, 'd5520b8');

  msg(70, 'worker-6', 'user', 'If a guest makes an account later, should their older guest orders show up in it? This is a privacy choice.', { th: 'priv', part: 'acct', kind: 'ask' });
  E.push({ t: 71, k: 'ask', id: 'privacy' });
  msg(71.5, 'user', 'worker-6', '', { th: 'priv', part: 'acct', answer: 'privacy' });
  msg(73.3, 'worker-6', 'user', '', { th: 'priv', part: 'acct', reply: 'privacy' });
  merge(72, 5); merge(72.6, 8);
  check(74, 'worker-4', 4, 'npm test -- confirm', 0, '0a6f3b9');
  check(75, 'worker-9', 12, 'npm test -- queue', 0, '88d1c04');
  check(76, 'worker-10', 13, 'npm test -- inbox', 0, '2e9b7fd');
  check(78, 'worker-6', 10, 'npm test -- password', 0, 'a1b2c3d');

  msg(79, 'worker-6', 'orch', 'Set a password passed. Please merge it.', { th: 'merge', part: 'acct' });
  E.push({ t: 80, k: 'merging' });
  [[80.6, 11], [81.6, 4], [82.6, 12], [83.6, 13], [84.6, 10]].forEach(([t, id]) => merge(t, id));
  check(86.5, 'orch', 0, 'npm run test:checkout', 0, 'f19c6e5', 'The order check, on the merged work.');
  msg(88, 'orch', 'user', 'All six parts are on the integration branch. npm run test:checkout, exit 0. Trunk is unchanged until you land it.', { th: 'handoff', kind: 'handoff' });
  E.push({ t: 88, k: 'handoff' });

  /* A few words per message, for the sidebar miniature. Never cut off by the layout. */
  const gists = { 'user>orch': ['States the goal'], 'orch>user': ['Proposes six parts', 'Hands off, check passed'], 'user>all': ['Approves the order'],
    'worker-3>all': ['Claims guest payment', 'Proposes a better split', 'Claims the charge'], 'orch>worker-3': ['Go with that split'], 'worker-3>worker-6': ['Copy orders is gone'],
    'worker-6>worker-3': ['Takes the smaller task'], 'worker-2>worker-4': ['Who owns order.ts?', 'Committed the type'], 'worker-4>worker-2': ['Yes, build on yours'],
    'worker-5>worker-1': ['Does the cart id last?'], 'worker-1>worker-5': ['No, only 24 hours'], 'worker-5>worker-4': ['Use a signed link'],
    'worker-3>orch': ['Asks for a teammate'], 'worker-4>orch': ['Asks for a teammate'], 'orch>all': ['Adds worker-9', 'Adds worker-10'], 'orch>worker-6': ['You are drifting'],
    'worker-6>orch': ['Fixing the drift', 'Asks for a merge'], 'worker-8>worker-9': ['Two payment rows?'], 'worker-9>worker-8': ['Key it on the event id'],
    'worker-6>user': ['Asks you about privacy', 'Takes your answer'], 'user>worker-6': ['Answers'] };
  E.sort((a, b) => a.t - b.t);
  const seen = {};
  E.forEach((e) => {
    if (e.k !== 'msg') return;
    const key = e.from + '>' + e.to, i = seen[key] = (seen[key] ?? -1) + 1;
    e.gist = e.kind === 'backbrief' && !(gists[key] || [])[i] ? 'Claims a task' : (gists[key] || [])[i] || 'Message';
  });
  E.forEach((e, i) => { e.id = 'e' + i; });

  const asks = {
    approve: { at: 3.5, title: 'Approve the order?', options: [['yes', 'Approve the order']] },
    privacy: { at: 71, title: 'worker-6 asks: show older guest orders in a new account?', options: [['confirm', 'Yes, after they confirm the email'], ['none', 'No, only new orders']] },
  };
  const privacy = {
    confirm: ['Yes, but only after they confirm the email address.', 'Older orders appear after the email is confirmed. Adding that to my task.'],
    none: ['No. Keep older guest orders out. Show only new ones.', 'Only new orders will show. I will leave older guest orders as they are.'],
  };
  return { goal, title, length, parts, harness, tasks, events: E, moments, asks, privacy };
})();
