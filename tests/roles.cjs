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
    const button = name => p.getByRole("button", { name, exact: true });
    await p.addInitScript(() => {
      window.calls = [];
      window.isTauri = true;
      window.__TAURI_INTERNALS__ = {
        metadata: { currentWindow: { label: "main" } },
        transformCallback: () => 0,
        invoke: async (cmd, args) => {
          window.calls.push(cmd);
          if (cmd === "config") return {
            windows: true, last: "saved-host", aliases: {}, code: "demo1234"
          };
          if (cmd === "host") return args.start ? "192.168.1.4:7943" : "";
          if (cmd === "status") return { name: "Saved PC", pointer: true };
        }
      };
    });
    await p.emulateMedia({ reducedMotion: "reduce" });
    for (const theme of ["steam", "xbox"]) {
      await p.goto("http://127.0.0.1:" + server.address().port);
      await p.evaluate(t => localStorage.prefs = JSON.stringify({theme: t}), theme);
      await p.reload();
      await p.waitForSelector("#launch", { state: "detached" });
      await p.evaluate(() => document.fonts.ready);
      for (const [width, height] of [[660,440], [1160,740]]) {
        await p.setViewportSize({width,height});
        if (process.env.SCREEN_DIR) await p.screenshot({path:path.join(process.env.SCREEN_DIR,theme+width+".png")});
        assert(await p.locator(".role-menu").evaluate(el=>el.scrollHeight<=el.clientHeight+1));
      }
      assert(!await p.evaluate(()=>window.calls.includes("config")));
      await button("Host").tap();
      await button("Start host").waitFor();
      assert.equal(await p.locator(".keys, nav, footer, .connect").count(),0);
      if (process.env.SCREEN_DIR) await p.screenshot({path:path.join(process.env.SCREEN_DIR,theme+"host.png")});
      await button("Start host").tap();
      await button("Stop host").waitFor();
      await button("Main menu").tap();
      await button("Cancel").tap();
      assert(!await p.evaluate(()=>window.calls.includes("status")));
      await button("Main menu").tap();
      await p.locator("dialog[open]").getByText("Stop host").tap();
      await button("Client").tap();
      await p.waitForSelector(".linked", { timeout: 2000 });
      await p.waitForSelector(".keys");
      await button("Main menu").tap();
      await button("Disconnect").tap();
      await button("Host").tap();
      await button("Start host").waitFor();
      assert.equal(await p.evaluate(()=>window.calls.filter(c=>c==="prepare_exit").length),2);
      console.log(theme, "role selection, isolation, cancellation and reconnect passed");
    }
  } catch (e) {
    console.error(e);
    process.exitCode = 1;
  } finally {
    await b?.close();
    server.close();
  }
});
