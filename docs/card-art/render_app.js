const { chromium } = require('playwright');
const fs = require('fs');
(async () => {
  const man = JSON.parse(fs.readFileSync('/tmp/appart/manifest.json'));
  const out = process.argv[2];
  const b = await chromium.launch();
  const pages = {};
  for (const [name, sc] of man) {
    if (!pages[sc]) pages[sc] = await b.newPage({ deviceScaleFactor: sc, viewport: { width: 400, height: 400 } });
    const p = pages[sc];
    await p.goto('file:///tmp/appart/' + name + '.html');
    await p.evaluate(() => document.fonts.ready);
    await (await p.$('#w')).screenshot({ path: out + '/' + name + '.png', omitBackground: true });
  }
  await b.close();
})();
