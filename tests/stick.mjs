import assert from "node:assert/strict";
import { StickMouse, choose, keyOf } from "../src/controller.ts";
const stick = new StickMouse();
const opts = {
  deadZone: 0.18,
  stickSpeed: 5,
  acceleration: true,
  axes: "auto",
};
const pad = { index: 0, id: "deck", mapping: "standard" };
let time = 0;
const move = (...axes) => stick.sample({ ...pad, axes }, opts, (time += 8), 8);
function still(...axes) {
  for (let i = 0; i < 50; i++) assert.deepEqual(move(...axes), [0, 0]);
}
still(0, -1);
still(1, -1);
still(0, 0);
assert.deepEqual(move(1, -0.12), [64, 0]);
assert.deepEqual(move(0, 1), [0, 64]);
still(NaN, 0);
still(1, 0);
pad.mapping = "";
still(0, 0);
still(1, 0);
opts.axes = "2";
still(0, -1, 0, 0);
assert.deepEqual(move(0, -1, -1, 0), [-64, 0]);
pad.index = 2;
still(0, 0, 1, 0);
assert.equal(choose([pad], "unplugged"), undefined);
assert.equal(choose([pad], keyOf(pad)), pad);
assert.equal(choose([pad, { ...pad, index: 1 }], ""), undefined);
console.log("Passed drift, gain, invalid axes, mapping and device selection");
