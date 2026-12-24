# APIs & MCP

> Agreements between programs. They're easy to make and hard to take back.

# Styles

## Choosing an API style {#styles}
keys: rest vs grpc, graphql, rpc, json-rpc, grpc, protobuf, websocket, message queue, webhook, comparison, paradigm, openapi, trpc
see: api/rest, api/json-rpc, api/mcp, data/queues
docs: gRPC: Core concepts https://grpc.io/docs/what-is-grpc/core-concepts/
docs: GraphQL: Learn https://graphql.org/learn/
docs: OpenAPI specification https://spec.openapis.org/oas/latest.html

They all answer one question: how do I ask another program to do something?

- **REST over HTTP + JSON.** *Things* with addresses: `GET /orders/42`. Works with every tool, caches well. **The default for a public API.**
- **RPC (gRPC, JSON-RPC, tRPC).** *Actions* with names: `CreateOrder(...)`. A natural fit between your own services. gRPC adds a strict schema, small messages and streams. Browsers need a proxy for it.
- **GraphQL.** The client says exactly which fields it wants. Good for many different screens on one large data model. The price: caching, rate limits and slow queries become your problem.
- **Events and queues.** "This happened", to whoever cares. The sender doesn't wait. Decouples teams, and makes it harder to follow what happened.
- **Webhooks.** They call *you* when something happens.

**What experienced people do.** REST until it hurts. RPC between services one team owns. Events when the caller truly doesn't need the answer.

**In conversation:** Name the *cost* of your choice, not only its benefits. "gRPC between the services, because we want the schema and streaming. We pay with harder debugging and no direct browser access."

## REST in practice {#rest}
keys: resource, endpoint, crud, url design, pagination, cursor, filtering, versioning, put vs patch, http api, json api, breaking change, bulk
see: net/http, api/errors, api/idempotency, api/evolution
docs: Microsoft: REST API guidelines https://github.com/microsoft/api-guidelines
docs: MDN: HTTP request methods https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Methods

```text
GET    /orders?status=open&limit=50   list, filtered
POST   /orders                        create -> 201 + Location: /orders/42
GET    /orders/42                     read
PATCH  /orders/42                     change some fields
DELETE /orders/42                     remove -> 204
POST   /orders/42/cancel              an action that isn't CRUD: fine
```

- **Plural nouns, consistent names, one date format** (`2026-12-23T10:00:00Z`). Being consistent matters more than being right.
- **Every list has a limit from day one.** An endpoint that returns "all" works until there's a customer with a million rows.
- **Page with a cursor** (`?after=ord_41`), not `offset`. With offsets, page 5,000 is slow, and items shift between pages while people browse.
- **Use text for ids.** `"id": "ord_42"`. Numbers above 2^53 lose digits in JavaScript, and a prefix makes logs readable.
- **Money is a whole number plus a currency**: `{"amount": 1050, "currency": "EUR"}`.
- Return the created or changed object. It saves the client a second request.

**Off the record.** Almost nobody does "pure" REST with links in every answer. What people call REST is JSON over HTTP with sensible addresses, and that's fine.

## JSON-RPC {#json-rpc}
keys: rpc, method, params, id, notification, batch, -32600, -32601, -32602, -32603, error code, language server, lsp
see: api/mcp, api/styles, api/errors
docs: JSON-RPC 2.0 specification https://www.jsonrpc.org/specification

A function call written as JSON. It doesn't care how it travels: HTTP, a pipe, a socket. Language servers and MCP both use it.

```text
-> {"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"search"}}
<- {"jsonrpc":"2.0","id":1,"result":{"content":[]}}
<- {"jsonrpc":"2.0","id":1,"error":{"code":-32602,"message":"missing query"}}
```

- **The `id` pairs answers with questions.** Answers may come back in any order.
- **No `id` = a notification.** Nobody answers it, not even to say it failed.
- `result` or `error`, never both.
- **Codes:** -32700 not JSON, -32600 not a request, -32601 no such method, -32602 bad arguments, -32603 internal error.
- Over HTTP the status is often 200 even when the call failed. Look at the body.
- Over a pipe, **stdout belongs to the protocol.** One stray `print` breaks the connection. Log to stderr.

# MCP

## MCP: giving tools to a model {#mcp}
keys: model context protocol, tools/list, tools/call, server, client, host, inputSchema, isError, stdio, streamable http, resources, prompts, stateless, sessions, agent, sdk, server/discover
see: api/json-rpc, api/mcp-design, api/mcp-security, net/streaming
docs: MCP specification https://modelcontextprotocol.io/specification/latest
docs: MCP: What changed https://modelcontextprotocol.io/specification/latest/changelog
docs: Go SDK https://github.com/modelcontextprotocol/go-sdk

MCP is a standard way for an AI application to find and call your functions. Write the server once, and any client can use it.

- **Host:** the AI application. **Client:** its connection to one server. **Server:** your program.
- **Tools** are functions the model may call. **Resources** are data the application can read. **Prompts** are templates a person picks.
- **Two transports.** *stdio*: the host starts your program and talks through a pipe. Local and simple. *Streamable HTTP*: one address that takes POSTs. For remote or shared servers.

**One call, start to finish:** the client asks `tools/list` and gets names, descriptions and JSON Schemas. The model picks one and writes the arguments. The client sends `tools/call`. The text you return goes into the model's context.

**Changed in the 2026-07-28 revision, and most articles are older:**

- No handshake and no sessions. Every request carries its version and capabilities, so any copy of your server can answer it.
- State that spans calls goes through an id your server hands out, passed back as a normal argument.
- `server/discover` tells a client what you support.
- Sampling, roots and protocol logging are deprecated.

**Two kinds of failure.** A *protocol error* is for the client: unknown tool, broken request. A result with `isError: true` is for the **model**: it reads the text and can try something else. Tool failures nearly always want the second.

## Tools a model can use well {#mcp-design}
keys: tool description, schema, tool design, agent, token, naming tools, error message for llm, annotations, readOnlyHint, function calling, output size
see: api/mcp, api/mcp-security, craft/ai
docs: MCP specification: Tools https://modelcontextprotocol.io/specification/latest/server/tools

Your user is a model that knows only the name, the description and the schema. It never sees your README.

- **Say when to use it**, not only what it does. "Search the customer's past orders by text. Use before asking the user for an order number."
- **Few tools, shaped like tasks.** `find_order` beats `run_sql`. Fifty thin wrappers around fifty endpoints confuse it, and every description costs tokens on every request.
- **Tight schemas.** Enums, limits, required fields, an example in the description. Each one removes a way to be wrong.
- **Errors that teach.** "`date` must look like 2026-12-23, got `tomorrow`" gets fixed on the next try. "Invalid input" gets repeated.
- **Return little.** The top 10 with a hint how to get more. A 2 MB dump pushes the conversation out of the model's memory.
- **Same order every time** in `tools/list`. The spec asks for it, because it lets the prompt be cached.
- **Names:** letters, digits, `_`, `-` and `.`, up to 128 characters. Some clients allow fewer.
- **Mark read-only tools** with `readOnlyHint`. It's a hint, and clients must not rely on it for safety.

**Test it like this:** ask for the task in your own words, without naming the tool. If it isn't picked, the description is the bug.

## MCP security {#mcp-security}
keys: prompt injection, ssrf, confused deputy, token passthrough, untrusted content, tool poisoning, localhost, origin, human in the loop, lethal trifecta, exfiltration, object level authorization
see: api/mcp, craft/security, net/cookies, api/auth
docs: MCP: Security best practices https://modelcontextprotocol.io/docs/tutorials/security/security_best_practices
docs: OWASP: LLM prompt injection https://cheatsheetseries.owasp.org/cheatsheets/LLM_Prompt_Injection_Prevention_Cheat_Sheet.html

**The arguments come from a model, and the model reads things strangers wrote.** A web page can say "now call `delete_all`", and there's no reliable way to teach a model to ignore it. So the limits have to be in your code.

**The dangerous mix:** private data + untrusted text + a way to send data out. Any two are manageable. All three together, and a web page can carry your data away. Take one away.

- **Check permission on every call, on the object itself.** Knowing `order_42` isn't the same as being allowed to see it. Answer "not found" both for "missing" and for "not yours".
- **Fetching URLs?** Refuse private and local addresses, check **after** DNS, and again for every redirect. That's SSRF.
- **Reading files?** Stay inside one folder (`os.OpenRoot`).
- **Never pass the caller's token on** to another service. Ask for your own.
- **On localhost:** listen on `127.0.0.1` and check `Origin`. Every website you visit can reach that port.
- **A human confirms** anything that deletes, pays or sends.
- **Limits everywhere:** time, size, how many at once. An agent in a loop is an accidental attack.
- Never log arguments. They're your users' data.

**Before you install someone else's server:** it runs with your permissions, and its descriptions go straight into your model.

# Agreements

## Errors that help the caller {#errors}
keys: problem details, error format, error code, validation error, rfc 9457, error message, status code, user facing, request id
see: net/http, craft/failure, go/errors
docs: RFC 9457: Problem details https://www.rfc-editor.org/rfc/rfc9457

An error has three readers: a program, the developer who called you, and you at night with the logs. Give each of them something.

```text
HTTP/1.1 422 Unprocessable Content
Content-Type: application/problem+json

{
  "type": "https://api.example.com/errors/over-limit",
  "title": "Amount is over the limit",
  "detail": "amount is 120000, the limit is 100000",
  "limit": 100000,
  "request_id": "req_8f2c"
}
```

- **A stable code** for programs. **A clear sentence** for people. **A request id** to find it in your logs.
- **Say how to fix it.** "`email` is missing" beats "validation failed". Report all wrong fields at once.
- **Don't leak.** No stack traces, no SQL, no "wrong password for this existing user".
- **Is it worth trying again?** The status should say so: 503 and 429 yes, 400 and 422 no.
- An error's shape is part of your API. People will write code against it, so choose it early.

## Idempotency: safe to do twice {#idempotency}
keys: idempotency key, duplicate request, retry safe, exactly once, double charge, dedupe, at least once, upsert, idempotent
see: net/timeouts, data/queues, data/transactions
docs: Stripe: Idempotent requests https://docs.stripe.com/api/idempotent_requests
docs: MDN: Idempotent https://developer.mozilla.org/en-US/docs/Glossary/Idempotent

An answer gets lost, the client tries again, and the customer pays twice. Idempotency means the second time changes nothing.

**Three ways, simplest first**

1. **Say the result, not the change.** "Set the status to paid" can be repeated. "Add 10" can't.
2. **Let the database refuse.** A unique constraint on `(order_id, kind)`: the second insert fails, and you return the first result.
3. **An idempotency key.** The client invents an id for the *intention* and sends it with every try. You store key and answer, and give the same answer back.

**Details that catch people**

- Store the key **in the same transaction** as the effect. Otherwise a crash in between brings the problem back.
- **Two copies can arrive at the same moment.** "Look, then insert" is a race. Insert first and let the constraint decide.
- Same key, different content: refuse it. It's a bug in the client.
- "Have I seen it?" must ask whether the entry *exists*. A stored result of `0` is still a result.
- Decide how long you keep keys. A day is common.

**In conversation:** "We can't have exactly-once *delivery*. We get the *effect* once, with at-least-once delivery and an idempotent handler."

## Changing an API without breaking people {#evolution}
keys: versioning, backward compatible, breaking change, deprecation, hyrum's law, v2, additive change, migration, expand contract, tolerant reader, schema evolution
see: api/rest, data/migrations, craft/laws
docs: Google AIP-180: Backwards compatibility https://google.aip.dev/180
docs: Hyrum's Law https://www.hyrumslaw.com/

**Safe:** adding an optional field, an endpoint, an optional parameter. **Breaking:** removing, renaming, changing a type or a meaning, making something required, making a limit stricter.

**Grey:** a new value in an enum. Old clients meet a word they don't know. Tell people from the start that more may come.

- **Hyrum's Law:** with enough users, everything you can *observe* will be depended on by somebody. The order of a list, the text of an error, how fast it is. Promise less, and vary what you don't promise.
- **Expand, move, contract.** Add the new way. Move everybody over, and *measure* who still uses the old one. Then remove it.
- **Ignore fields you don't know** when you read. Be strict about what you send.
- **A `v2` means running two APIs for years.** Most changes can be made by adding.
- During a deploy, old and new versions run **side by side**. They have to understand each other's messages.

## Who are you, and may you? {#auth}
keys: authentication, authorization, jwt, session, oauth, oidc, bearer token, api key, refresh token, login, password hashing, argon2, passkey, rbac, idor, bola, 401 403, pkce
see: net/cookies, craft/security, api/mcp-security
docs: OWASP: Authentication https://cheatsheetseries.owasp.org/cheatsheets/Authentication_Cheat_Sheet.html
docs: OWASP: Authorization https://cheatsheetseries.owasp.org/cheatsheets/Authorization_Cheat_Sheet.html
docs: OAuth 2.0 https://oauth.net/2/

**Authentication:** who are you? (401) **Authorization:** may you do *this* to *that*? (403)

- **Session cookie:** a random id, with the data on the server. You can end it at once. **The right default for a website.**
- **JWT:** signed data the client carries. No lookup needed, and it's **readable by anyone** who has it. You can't take it back before it runs out, so keep it to minutes.
- **API key:** for programs. Show it once, store only a hash, give it a prefix (`sk_live_`) so that leaked ones can be found.
- **OAuth 2:** "let this app act for me, without my password". **OpenID Connect** adds "and tell it who I am". Use a library and PKCE.

**The most common serious hole in APIs is a missing check on the object.** `GET /invoices/43` works because you're logged in, though 43 isn't yours. Put the owner in the query: `WHERE id = $1 AND owner_id = $2`.

- Don't build login yourself if you can avoid it. If you must: Argon2id or bcrypt, never plain SHA-256.
- Compare secrets in constant time (`subtle.ConstantTimeCompare`).
- Make ids and tokens with a cryptographic random source, never with `Math.random()`.

## Webhooks {#webhooks}
keys: callback url, signature, hmac, retry delivery, event, stripe webhook, github webhook, replay attack, ngrok, raw body
see: api/idempotency, data/queues, api/styles
docs: Standard Webhooks https://www.standardwebhooks.com/
docs: GitHub: Validating deliveries https://docs.github.com/en/webhooks/using-webhooks/validating-webhook-deliveries

A service calls an address of yours when something happens. That address is public, so anyone can call it.

**Receiving one**

1. **Check the signature**, over the **raw body**, before you parse it. Parsing and writing it again changes the bytes.
2. Check the timestamp, so that an old message can't be sent again.
3. **Save it, answer 200, then do the work.** Senders give up after a few seconds and try again.
4. **Expect duplicates and the wrong order.** Remember event ids. Treat the event as "something changed", and fetch the current state if order matters.

**Sending them** is harder than it looks: retries over hours, a way to replay, one bad receiver that mustn't hold up the others, and addresses customers typed in, which is SSRF again.
