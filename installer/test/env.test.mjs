import assert from "node:assert/strict";
import test from "node:test";
import { isLocalInstance } from "../env.js";

const at = (url) => isLocalInstance(new URL(url));

test("the own computer is a local instance", () => {
  assert.equal(at("http://localhost:8080/"), true);
  assert.equal(at("http://LOCALHOST/console.html"), true);
  assert.equal(at("http://127.0.0.1:8081/index.html"), true);
  assert.equal(at("http://[::1]:8080/"), true);
  assert.equal(at("https://localhost/"), true);
  assert.equal(at("file:///C:/work/installer/index.html"), true);
});

test("the published site and look-alikes are not", () => {
  assert.equal(at("https://example.github.io/murlocgotchi/"), false);
  assert.equal(at("https://thevaan.github.io/MurlocGotchi/console.html"), false);
  assert.equal(at("http://localhost.example.com/"), false);
  assert.equal(at("http://127.0.0.1.example.com/"), false);
  assert.equal(at("http://192.168.1.20:8080/"), false);
  assert.equal(at("http://example.com/localhost"), false);
});

test("a missing or odd location is not local", () => {
  assert.equal(isLocalInstance(null), false);
  assert.equal(isLocalInstance({}), false);
  assert.equal(isLocalInstance({ hostname: undefined, protocol: "https:" }), false);
  assert.equal(isLocalInstance({ hostname: "::1", protocol: "http:" }), true);
  assert.equal(isLocalInstance({ hostname: "[::1]", protocol: "http:" }), true);
});
