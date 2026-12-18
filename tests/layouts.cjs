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
    p.setDefaultTimeout(8000);
    p.on("pageerror", console.error);
    await p.goto("http://127.0.0.1:" + server.address().port);
    await p.getByRole("button", { name: "Client", exact: true }).tap();
    await p.waitForSelector(".keys");
    await p.waitForSelector("#launch", { state: "detached" });
    await p.evaluate(() => document.fonts.ready);
    const theme = () => p.locator("html").getAttribute("data-theme");
    const tab = (name) => p.getByRole("button", { name, exact: true });
    assert.equal(await p.title(), "Companion Deck");
    assert.equal(await theme(), "steam");
    const logoColor = () =>
      p
        .locator(".brand .deck-logo")
        .evaluate((el) => getComputedStyle(el).backgroundColor);
    assert.equal(await logoColor(), "rgb(255, 255, 255)");
    const keys = await p.locator(".keys").boundingBox();
    const pad = await p.locator(".padrow").boundingBox();
    await tab("Settings").tap();
    await tab("Xbox 360 NXE").tap();
    assert.equal(await theme(), "xbox");
    assert.equal(await logoColor(), "rgb(25, 113, 10)");
    assert.equal(
      await tab("Xbox 360 NXE").getAttribute("aria-pressed"),
      "true",
    );
    await tab("Close").tap();
    assert.deepStrictEqual(await p.locator(".keys").boundingBox(), keys);
    assert.deepStrictEqual(await p.locator(".padrow").boundingBox(), pad);
    await p.reload();
    await p.getByRole("button", { name: "Client", exact: true }).tap();
    await p.waitForSelector(".keys");
    assert.equal(await theme(), "xbox");
    await p.waitForSelector("#launch", { state: "detached" });
    await tab("Settings").tap();
    await tab("Reset preferences").tap();
    assert.equal(await logoColor(), "rgb(255, 255, 255)");
    assert.equal(await theme(), "steam");
    await tab("Close").tap();
    console.log(
      "Default, live switching, geometry, persistence and reset passed",
    );
    for (let pos of ["Right", "Below", "Above"]) {
      await p.getByLabel("Settings").tap();
      await p
        .locator(".layouts")
        .getByRole("button", { name: pos, exact: true })
        .tap();
      if (pos === "Right")
        await p.screenshot({
          path: path.join(require("os").tmpdir(), "legion-choices.png"),
        });
      await p.getByLabel("Close", { exact: true }).tap();
      await p.reload();
      await p.getByRole("button", { name: "Client", exact: true }).tap();
      await p.waitForSelector(".keys");
      await p.waitForSelector("#launch", { state: "detached" });
      for (let [width, height] of [
        [1160, 740],
        [800, 500],
        [1280, 800],
        [660, 440],
      ]) {
        await p.setViewportSize({ width, height });
        const pad = await p.locator(".padrow").boundingBox(),
          kbd = await p.locator(".keys").boundingBox();
        assert(
          pos === "Right"
            ? pad.x >= kbd.x + kbd.width
            : pos === "Above"
              ? pad.y + pad.height <= kbd.y
              : pad.y >= kbd.y + kbd.height,
        );
        let overflow = await p.evaluate(() =>
          [...document.querySelectorAll(".key,.mousekey,.track")]
            .filter(
              (k) =>
                k.scrollWidth > k.clientWidth + 2 ||
                k.scrollHeight > k.clientHeight + 2,
            )
            .map((k) => k.innerText),
        );
        console.log(pos, width, overflow);
        if (width === 1160 || width === 660)
          await p.screenshot({
            path: path.join(
              require("os").tmpdir(),
              "legion-" + pos + width + ".png",
            ),
          });
      }
      await p.locator("footer button").first().tap();
      assert(!(await p.locator(".padrow").count()));
      await p.locator("footer button").first().tap();
      assert(
        (await p.locator("section.surface").getAttribute("data-position")) ===
          pos.toLowerCase(),
      );
    }
  } catch (e) {
    console.error(e);
    process.exitCode = 1;
  } finally {
    await b?.close();
    server.close();
  }
});
