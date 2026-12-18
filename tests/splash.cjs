const { chromium } = require("playwright-core"),
  http = require("http"),
  fs = require("fs"),
  path = require("path"),
  assert = require("assert");
const root = path.resolve("dist");
const server = http.createServer((req, res) => {
  let f = path.join(root, req.url === "/" ? "index.html" : req.url);
  if (!f.startsWith(root + path.sep) || !fs.existsSync(f))
    return res.writeHead(404).end();
  res.setHeader(
    "Content-Type",
    {
      ".svg": "image/svg+xml",
      ".js": "text/javascript",
      ".html": "text/html",
      ".css": "text/css",
      ".woff2": "font/woff2",
    }[path.extname(f)] || "application/octet-stream",
  );
  res.end(fs.readFileSync(f));
});
server.listen(0, "127.0.0.1", async () => {
  let b;
  try {
    b = await chromium.launch({ channel: "msedge", headless: true });
    let p = await b.newPage({ hasTouch: true });
    p.setDefaultTimeout(6500);
    p.on("pageerror", console.error);
    await p.goto("http://127.0.0.1:" + server.address().port);
    await p.waitForSelector(".role-menu");
    await p.evaluate(() => document.fonts.ready);

    await p.waitForTimeout(770);
    await p.screenshot({
      path: path.join(require("os").tmpdir(), "legion-launch.png"),
    });
    await p.waitForSelector("#launch", { state: "detached" });
    assert(!(await p.locator("#app").evaluate((e) => e.inert)));
    await p.getByRole("button", { name: "Client", exact: true }).tap();
    await p.locator("[aria-label=A]").tap();
    assert((await p.locator(".preview").innerText()).startsWith("a"));
    await p.reload();
    await p.locator("#launch").tap();
    assert((await p.locator("#launch").count()) === 0);
    await p.reload();
    await p.keyboard.press("Escape");
    assert((await p.locator("#launch").count()) === 0);
    await p.emulateMedia({ reducedMotion: "reduce" });
    await p.reload();
    assert(
      await p
        .locator("#launch")
        .evaluate((e) => e.getAnimations({ subtree: true }).length === 0),
    );
    await p.waitForSelector("#launch", { state: "detached" });
    console.log("Splash, typing, skip, reduced motion passed");
  } catch (e) {
    console.error(e);
    process.exitCode = 1;
  } finally {
    await b?.close();
    server.close();
  }
});
