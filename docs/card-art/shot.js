const { chromium } = require('playwright');
(async () => {
  const dir = process.argv[2];
  const scale = Number(process.argv[3] || 1);
  const b = await chromium.launch();
  const p = await b.newPage({ viewport: { width: 1820, height: 200 }, deviceScaleFactor: scale });
  for (const n of ['sheet-felt', 'sheet-nights', 'sheet-day', 'themes']) {
    await p.goto('file://' + dir + '/' + n + '.html');
    await p.waitForTimeout(400);
    const w = await p.evaluate(() => document.body.scrollWidth);
    await p.setViewportSize({ width: w, height: 200 });
    await p.screenshot({ path: dir + '/' + n + '.png', fullPage: true });
  }
  await b.close();
})();
