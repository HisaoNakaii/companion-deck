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
    p.setDefaultTimeout(3500);
    p.on("pageerror", console.error);
    await p.goto("http://127.0.0.1:" + server.address().port);
    await p.getByRole("button", { name: "Client", exact: true }).tap();
    await p.waitForSelector(".keys");
    await p.waitForSelector("#launch", { state: "detached" });
    await p.evaluate(() => document.fonts.ready);
    for (let [width, height] of [
      [1160, 740],
      [800, 500],
      [1280, 800],
      [660, 440],
    ]) {
      await p.setViewportSize({ width, height });
      console.log(
        width,
        await p.evaluate(() => [
          document.querySelector(".keys").getBoundingClientRect().bottom,
          document.querySelectorAll(".key").length,
          [...document.querySelectorAll("button")]
            .filter((k) => k.scrollWidth > k.clientWidth + 2)
            .map((k) => k.innerText),
        ]),
      );
      await p.screenshot({
        path: require("os").tmpdir() + "/legion-touch-" + width + ".png",
      });
    }
    let tap = async (s) => p.locator(s).first().tap();
    await tap('[aria-label="Shift"]');
    await tap('[aria-label="A"]');
    await tap('[aria-label="B"]');
    console.log("preview", await p.locator(".preview").innerText());
    assert((await p.locator(".preview").innerText()).startsWith("Ab"));
    await tap("footer button");
    assert((await p.locator(".track").count()) === 0);
    await tap("footer button");
    await tap(".connect");
    assert.equal(await p.getByRole("button", { name: "Host", exact: true }).count(), 0);
    await tap("[aria-label=Close]");
    await tap("text=System");
    await tap("text=Decks");
    await tap("text=Create page");
    await tap("text=Save");
    await tap(".tile");
    await p.locator(".dialog input").first().fill("Copy");
    await p.locator(".dialog input").last().fill("Ctrl+C");
    await tap("text=Save");
    await p.reload();
    await p.getByRole("button", { name: "Client", exact: true }).tap();
    await p.waitForSelector(".tile");
    console.log("Saved", await p.locator(".tile").first().innerText());
  } catch (e) {
    console.error(e);
    process.exitCode = 1;
  } finally {
    await b?.close();
    server.close();
  }
});
