# TypeScript

> JavaScript with a proof-reader. The types check your code, then vanish before it runs.

# First hour

## What TypeScript is, and isn't {#primer}
keys: basics, types erased, runtime, compile, tsc, inference, annotation, interface vs type, getting started, any, unknown, satisfies
see: ts/narrowing, ts/unions, ts/tsconfig
docs: The TypeScript Handbook https://www.typescriptlang.org/docs/handbook/intro.html
docs: TypeScript for JavaScript Programmers https://www.typescriptlang.org/docs/handbook/typescript-in-5-minutes.html

The compiler checks your types and then **removes them**. Nothing checks anything while the program runs. That one fact explains most surprises.

```ts
type User = { name: string; age?: number }; // age may be missing

function greet(u: User): string {
  return `hi ${u.name}`; // annotate parameters; let results infer
}

const ports = { web: 80, api: 8080 } satisfies Record<string, number>;
ports.web; // satisfies checks the shape and keeps the exact keys

const raw: unknown = JSON.parse('{"name":"ada"}'); // unknown: prove it first
```

- **Shapes count, names don't.** Any object with a `name: string` is accepted, whatever it's called.
- **`any` switches checking off**, and it spreads. `unknown` is the honest version: you must check before use.
- **`as` is a promise from you, not a check.** `JSON.parse(x) as User` compiles and proves nothing.
- `type` or `interface`? Either. `type` can also do unions. Follow the repo.
- Annotate function parameters and exported functions. Let the rest infer.

## Narrowing: proving what you have {#narrowing}
keys: type guard, typeof, in operator, instanceof, possibly undefined, object is possibly null, TS2532, TS18048, TS18046, is of type unknown, predicate, optional chaining, non-null assertion
see: ts/unions, ts/parsing, ts/truthiness
docs: Handbook: Narrowing https://www.typescriptlang.org/docs/handbook/2/narrowing.html

After a check, the compiler knows more. That's narrowing.

```ts
function size(x: string | string[] | null): number {
  if (x === null) return 0;             // now string | string[]
  if (typeof x === "string") return x.length; // now string
  return x.join("").length;             // only string[] is left
}

function isUser(v: unknown): v is { name: string } { // your own guard
  return typeof v === "object" && v !== null && "name" in v && typeof v.name === "string";
}
```

- **`Object is possibly 'undefined'`** means "you haven't handled the missing case". Handle it. Don't silence it with `!`.
- `typeof null` is `"object"`. That's a very old mistake in JavaScript, so always check `null` as well.
- Narrowing is lost inside callbacks for variables that can change. Copy the value to a `const` first.
- A guard (`v is User`) is believed blindly. If its body is wrong, the compiler is wrong with you.

## Unions and exhaustive switches {#unions}
keys: discriminated union, tagged union, never, assertNever, exhaustive, literal type, enum, state, kind, not assignable to type never, TS2345, TS2322
see: ts/narrowing, rust/enums, craft/modeling
docs: Handbook: Discriminated unions https://www.typescriptlang.org/docs/handbook/2/narrowing.html#discriminated-unions

One field says which case it is. The compiler then knows which other fields exist.

```ts
type Load =
  | { kind: "waiting" }
  | { kind: "done"; rows: string[] }
  | { kind: "failed"; why: string };

function never(x: never): never {
  throw new Error(`unhandled: ${JSON.stringify(x)}`);
}

function text(s: Load): string {
  switch (s.kind) {
    case "waiting": return "…";
    case "done":    return `${s.rows.length} rows`; // rows exists only here
    case "failed":  return s.why;
    default:        return never(s); // add a case and this line stops compiling
  }
}
```

Compare `{ loading: boolean; rows?: string[]; error?: string }`. It allows "loading, with rows, and failed". The union can't say that, so nobody has to handle it.

- Literal unions (`"red" | "green"`) do most of what `enum` does and vanish at run time.
- **`not assignable to type 'never'`** in the default branch: you've found the case you forgot.

# The language underneath

## Objects, copies and const {#aliasing}
keys: reference, mutation, spread, shallow copy, structuredClone, const, readonly, freeze, immutable, as const, shared state, pure function
see: ts/arrays, ts/closures, craft/modeling
docs: MDN: Object references https://developer.mozilla.org/en-US/docs/Web/JavaScript/Guide/Data_structures
docs: MDN: structuredClone https://developer.mozilla.org/en-US/docs/Web/API/Window/structuredClone

`const` fixes the **name**, not the object. Two names can point at the same object.

```ts
const defaults = { retries: 3, tags: ["a"] };

const mine = defaults;               // the same object
const copy = { ...defaults };        // a new object, but tags is still shared
copy.tags.push("b");                 // changes defaults.tags too
const deep = structuredClone(defaults); // independent all the way down

function add(tags: readonly string[], t: string): string[] {
  return [...tags, t];               // give back a new array
}
```

- **Spread copies one level.** Nested objects are shared.
- A module-level object that a function changes is shared by every caller, and by every test.
- `readonly` is checked by the compiler only. `Object.freeze` works at run time, one level deep.
- `===` on objects asks "same object?", never "same contents?".

**What experienced people do.** They change data freely inside a function that just created it, and never change data that somebody handed them.

## Truthiness, equality and missing values {#truthiness}
keys: falsy, ==, ===, nullish coalescing, ??, ||, optional chaining, NaN, empty string, zero, undefined vs null, has, in
see: ts/narrowing, cs/numbers
docs: MDN: Falsy https://developer.mozilla.org/en-US/docs/Glossary/Falsy
docs: MDN: Nullish coalescing https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Operators/Nullish_coalescing

"Is it there?" and "is it truthy?" are different questions. `0`, `""` and `NaN` are there, and falsy.

```ts
//# declare const cfg: { port?: number; name?: string };
//# declare const stock: Map<string, number>;
const bad = cfg.port || 8080;  // a configured 0 becomes 8080
const good = cfg.port ?? 8080; // only null and undefined fall through

if (stock.has("sku")) { /* it exists, even if the count is 0 */ }
const n = stock.get("sku");
if (n !== undefined) { /* the same question, with the value in hand */ }
```

- Use `===`. The one accepted use of `==` is `x == null`, which means "null or undefined".
- `NaN !== NaN`. Use `Number.isNaN(x)`. For input, `Number.isSafeInteger(x)` or `Number.isFinite(x)`.
- `Number("")` is `0`, and `parseInt("12abc", 10)` is `12`. Check the text before you convert it.
- For untrusted keys use a `Map`, not `{}`. A plain object already has `constructor` and `__proto__` on it.

## Functions, closures and this {#closures}
keys: arrow function, this undefined, bind, callback, scope, let var, closure, hoisting, debounce, higher order
see: ts/async, ts/aliasing
docs: MDN: Closures https://developer.mozilla.org/en-US/docs/Web/JavaScript/Guide/Closures
docs: MDN: this https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Operators/this

A function remembers the variables around it, even after the outer function has returned.

```ts
function counter() {
  let n = 0;                 // private: only the returned function can reach it
  return () => ++n;
}
const next = counter();
next(); // 1
next(); // 2

class Timer {
  ticks = 0;
  tick = () => { this.ticks++; }; // an arrow keeps `this`
}
setInterval(new Timer().tick, 1000);
```

- **`this` is decided by how a function is called.** Pass `obj.method` as a callback and `this` is lost. Use an arrow, or `() => obj.method()`.
- `let` in a loop gives every turn its own variable. `var` shares one, which is why old code looks odd.
- A closure keeps everything it mentions in memory. A listener you never remove is the usual leak.
- In React, a "stale closure" is this same thing: the function remembers the values from the render it was made in.

## Async, promises and the event loop {#async}
keys: async await, promise.all, allSettled, race, event loop, microtask, unhandled rejection, abortcontroller, fetch, forgot await, floating promise, callback, settimeout, concurrency limit
see: net/timeouts, go/goroutines, ts/errors, cs/concurrency
docs: MDN: Using promises https://developer.mozilla.org/en-US/docs/Web/JavaScript/Guide/Using_promises
docs: Node: The event loop https://nodejs.org/en/learn/asynchronous-work/event-loop-timers-and-nexttick

One thread runs your code. Waiting happens elsewhere, and results queue up until the thread is free.

```ts
//# declare function load(id: string): Promise<string>;
//# async function demo(ids: string[]) {
for (const id of ids) await load(id);      // one after another: slow
await Promise.all(ids.map(load));          // all at once: fails at the first failure
await Promise.allSettled(ids.map(load));   // all at once: every outcome

const res = await fetch("https://example.com", {
  signal: AbortSignal.timeout(5000),       // fetch has no useful timeout by itself
});
if (!res.ok) throw new Error(`HTTP ${res.status}`); // a 500 does not throw
//# }
```

- **A forgotten `await`** gives you `Promise { <pending> }`, or an error nobody catches. The lint rule `no-floating-promises` finds them.
- **`forEach` doesn't wait** for an async callback. Use `for...of`, or `Promise.all` with `map`.
- **`Promise.all` over 10,000 items** opens 10,000 requests. Work in batches, or use a limit.
- **A long loop freezes everything**: no requests, no clicks, no timers. Split it up or use a worker.
- **One thread doesn't mean no races.** Between two `await`s anything can change. "Read, await, write" can lose an update.
- `return await` inside `try` matters. Without the `await`, the `catch` never sees the failure.

# Making it safe

## Untrusted input: parse, don't validate {#parsing}
keys: zod, valibot, schema, json.parse, unknown, validation, prototype pollution, __proto__, runtime check, cast, as, api response, boundary
see: ts/narrowing, craft/security, craft/modeling
docs: MDN: JSON.parse https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/JSON/parse
docs: OWASP: Prototype pollution https://cheatsheetseries.owasp.org/cheatsheets/Prototype_Pollution_Prevention_Cheat_Sheet.html

Types don't exist at run time, so a response, a form or a file can hold anything. Check it once, at the edge, and hand the rest of the program a real type.

```ts
type Parsed<T> = { ok: true; value: T } | { ok: false; error: string };

function parsePort(input: unknown): Parsed<{ port: number }> {
  if (typeof input !== "object" || input === null) {
    return { ok: false, error: "not an object" };
  }
  if (!("port" in input) || !Number.isSafeInteger(input.port)) {
    return { ok: false, error: "port must be a whole number" };
  }
  return { ok: true, value: { port: input.port as number } }; // a new, clean object
}
```

- **Order of checks:** size, then syntax (`JSON.parse` throws), then shape, then meaning.
- Build a **new** object from the fields you checked. Don't pass the original on: it may carry extra keys.
- Merging untrusted objects (`Object.assign`, deep-merge helpers) can poison every object through `__proto__`.
- With more than two or three shapes, use a schema library such as Zod or Valibot. You get the type for free: `type User = z.infer<typeof User>`.

## Errors: throw or return? {#errors}
keys: try catch, error cause, result type, custom error, unknown in catch, instanceof error, finally, typed errors, exception
see: ts/unions, api/errors, craft/failure
docs: MDN: Error cause https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/Error/cause

Signatures don't show what a function throws. So the community's habit is:

- **Expected outcomes are returned**: "not found", "over the limit", "bad input". A union the caller must look at.
- **Bugs and broken infrastructure are thrown**, and caught in one place near the top.

```ts
type Withdraw =
  | { ok: true; balance: number }
  | { ok: false; code: "over_limit"; limit: number }
  | { ok: false; code: "insufficient_funds"; balance: number };

//# declare function read(p: string): Promise<string>;
async function config(path: string): Promise<string> {
  try {
    return await read(path);
  } catch (e) { // e is unknown: anything can be thrown
    throw new Error(`cannot load ${path}`, { cause: e }); // keep the original
  }
}
```

- Give errors a **code** for programs and a **message** for people. Never make callers parse the message.
- An empty `catch {}` is where afternoons go to die. If you truly mean it, say why in a comment.
- Catch where you can *do* something. Everywhere else, let it pass.

## Generics and type tools {#generics}
keys: keyof, typeof, extends, infer, mapped type, conditional type, Partial, Pick, Omit, Record, ReturnType, indexed access, utility types
see: ts/unions, craft/abstraction
docs: Handbook: Generics https://www.typescriptlang.org/docs/handbook/2/generics.html
docs: Utility types https://www.typescriptlang.org/docs/handbook/utility-types.html

A type parameter ties two places together. If `T` appears only once, you don't need it.

```ts
function pluck<T, K extends keyof T>(items: T[], key: K): T[K][] {
  return items.map((i) => i[key]);
}
pluck([{ id: 1, name: "a" }], "name"); // string[]; "nmae" would not compile

type Job = { id: string; tries: number; note?: string };
type Patch = Partial<Omit<Job, "id">>;       // everything optional, no id
type ById = Record<Job["id"], Job>;          // look a field's type up
const LEVELS = ["low", "high"] as const;
type Level = (typeof LEVELS)[number];        // "low" | "high": one source of truth
```

**What experienced people do.** They derive types from one source and stop there. If a type needs three `infer`s and a comment, the next person can't change it. Clever types belong in libraries.

## tsconfig that catches bugs {#tsconfig}
keys: strict, noUncheckedIndexedAccess, exactOptionalPropertyTypes, module, moduleResolution, target, verbatimModuleSyntax, skipLibCheck, TS2307, cannot find module, esm, commonjs, typescript 7
see: ts/tooling, ts/narrowing
docs: TSConfig reference https://www.typescriptlang.org/tsconfig/
docs: Announcing TypeScript 7 https://devblogs.microsoft.com/typescript/announcing-typescript-7-0/

```text
{
  "compilerOptions": {
    "strict": true,                    the one that matters most
    "noUncheckedIndexedAccess": true,  list[0] may be undefined, because it may be
    "noEmit": true,                    a bundler or Bun runs the code; tsc only checks
    "skipLibCheck": true,              don't re-check other people's types
    "module": "preserve",              for bundlers and Bun; use "nodenext" for Node
    "target": "es2022"
  }
}
```

- **Bun, esbuild, Vite and Node strip types without checking them.** Code with type errors runs. Put `tsc --noEmit` in your CI, or nobody is checking.
- TypeScript 7 (July 2026) is a rewrite in Go, about ten times faster. The language is the same. Some tools built on the old compiler's API may lag behind, so check yours before upgrading.
- `Cannot find module` with a correct path is nearly always `module` / `moduleResolution`, or a missing `@types/...` package.
- Turning on `strict` in an old codebase: do it folder by folder, not in one heroic week.

## Runtimes, packages and tools {#tooling}
keys: node, bun, npm, pnpm, npx, package.json, lockfile, postinstall, eslint, prettier, biome, vitest, bun test, scripts, semver, supply chain, node_modules
see: tools/packages, craft/dependencies, ts/testing
docs: npm: scripts https://docs.npmjs.com/cli/v11/using-npm/scripts
docs: Bun documentation https://bun.com/docs

- **Node** is the default everywhere. **Bun** is a faster all-in-one: runtime, package manager, test runner.
- **`npm ci`** installs exactly what the lockfile says. `npm install` may change it. Use `ci` in CI.
- `^1.4.0` accepts any later 1.x. The lockfile is what really protects you.

**npm is the most attacked package registry there is.** Installing a package can run its `postinstall` script on your machine with your permissions. In 2025 the Shai-Hulud worm spread exactly that way and stole tokens as it went.

- Turn scripts off by default: `npm config set ignore-scripts true`. Bun blocks them, apart from a built-in list of well-known packages and the ones you put in `trustedDependencies`.
- Before adding one, ask: could I write this in 20 lines? Who maintains it? What does it pull in?
- Wait a few days before taking a brand-new release. Most hijacked versions are caught within hours.

## Testing TypeScript {#testing}
keys: bun test, vitest, jest, expect, toEqual, toBe, mock, playwright, testing library, snapshot, toThrow, describe
see: craft/testing, ts/async
docs: Bun: Test runner https://bun.com/docs/test
docs: Testing Library: Guiding principles https://testing-library.com/docs/guiding-principles

```ts
//# declare const expect: any; declare const test: any;
//# declare function cents(n: number): string;
//# declare function load(id: string): Promise<string>;
test.each([
  [0, "$0.00"],
  [-105, "-$1.05"],
])("cents(%p) is %p", (input: number, want: string) => {
  expect(cents(input)).toBe(want);
});

test("refuses fractions", () => {
  expect(() => cents(1.5)).toThrow(RangeError); // pass a function, don't call it
});

test("missing user", async () => {
  await expect(load("nobody")).rejects.toThrow("not found"); // await it!
});
```

- `toBe` is `===`. `toEqual` compares contents. For objects you want `toEqual`.
- **Forget the `await` before `expect(...).rejects` and the test always passes.**
- Mock what you can't control: time, network, randomness. If you mock your own modules, you're testing the mocks.
- For user interfaces, find things the way a person does: by label and text, not by CSS class.

## Arrays, maps and sets {#arrays}
keys: map, filter, reduce, sort numbers, toSorted, set, map object, find, flatMap, groupBy, iterate, at, includes, splice
see: cs/choosing, ts/aliasing
docs: MDN: Array https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/Array
docs: MDN: Map https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/Map

```ts
const ages = [10, 9, 1];
ages.toSorted();                  // [1, 10, 9]: sorts as TEXT
ages.toSorted((a, b) => a - b);   // [1, 9, 10], and ages is unchanged

const users = [{ id: "a", team: "x" }, { id: "b", team: "x" }];
const byId = new Map(users.map((u) => [u.id, u])); // one pass, then instant lookups
const teams = [...new Set(users.map((u) => u.team))]; // unique
byId.get("a")?.team;
```

- `sort`, `reverse` and `splice` change the array in place. `toSorted`, `toReversed`, `toSpliced` don't.
- **`users.find(...)` inside a loop** is the most common slow code in web apps. Build a `Map` first.
- `Map` and `Set` remember insertion order, and any value can be a key. They compare objects by identity.
- `reduce` that builds an object with `{...acc}` copies everything on every step. A `for...of` loop is faster and easier to read.

# Taste

## How TypeScript people think {#idioms}
keys: idiomatic, best practice, community, pragmatic, any is ok, type gymnastics, conventions, functional, classes
see: craft/abstraction, ts/unions, ts/parsing
docs: Do's and don'ts https://www.typescriptlang.org/docs/handbook/declaration-files/do-s-and-don-ts.html

- **Types are for the reader first.** A good type tells you what can happen without opening the function.
- **Functions and plain objects before classes.** Use a class when there is real state with rules around it.
- **Model states, not flags.** Three booleans make eight combinations, and five of them are nonsense.
- **Check at the edges, trust in the middle.** Validating again in every function is noise.
- **Named exports.** They rename and auto-import cleanly.

**Where practice bends the rules**

- One `as` or `any` with a comment, next to an untyped library, is better than forty lines of type acrobatics.
- `// @ts-expect-error reason` beats `// @ts-ignore`: it complains once the problem is gone.
- 100% strictness on day one in an old codebase kills the project's momentum. Stop the bleeding in new code first.

**In conversation:** "The types document the contract, and I validate at the boundary because they don't exist at run time."
