# Networks & HTTP

> How one program talks to another, and all the ways that goes wrong.

# Connections

## What happens when you open a URL {#request}
keys: dns, tcp, tls, http, browser, interview question, latency, round trip, handshake, request lifecycle, url parts
see: net/dns, net/ports, net/tls, net/http
docs: MDN: How browsers work https://developer.mozilla.org/en-US/docs/Web/Performance/Guides/How_browsers_work

The classic interview question. It's also the best map for finding a network problem, because you check the steps in order.

1. **DNS:** the name `example.com` becomes an address.
2. **TCP:** three messages set up a connection to that address and port. One round trip.
3. **TLS:** both sides agree on keys, and the server proves its name. One more round trip.
4. **HTTP:** the request goes out: method, path, headers, body.
5. A **load balancer** or proxy usually receives it and picks a server.
6. **Your code** runs, asks a cache or a database, and answers.
7. The client reads the status, headers and body, and often starts again for images and scripts.

**Numbers to have in your head**

- Same data centre: about 0.5 ms for a round trip. Across a continent: 40-70 ms. Across an ocean: 80-150 ms.
- So ten small requests one after another to another continent take a second, whatever your code does.

**That's why** connections are reused, why CDNs exist, and why "fewer round trips" beats "faster code" so often.

HTTP/2 sends many requests over one connection. HTTP/3 does the same over UDP (QUIC), so one lost packet doesn't hold up the others.

## Ports, addresses and localhost {#ports}
keys: ip address, port, 127.0.0.1, 0.0.0.0, bind, address already in use, EADDRINUSE, connection refused, ECONNREFUSED, listen, private network, nat, firewall, ipv6
see: net/request, tools/docker, os/descriptors
docs: MDN: What is a URL? https://developer.mozilla.org/en-US/docs/Learn_web_development/Howto/Web_mechanics/What_is_a_URL
docs: RFC 1918: Private addresses https://www.rfc-editor.org/rfc/rfc1918

An address finds the machine. A port finds the program on it.

```sh
lsof -nP -iTCP:8080 -sTCP:LISTEN   # who is listening on 8080?
nc -vz example.com 443             # can I reach that port at all?
```

- **`127.0.0.1`**: only this machine. **`0.0.0.0`**: every network it's on, including the café's Wi-Fi. Use the first while developing.
- **`address already in use`**: an old copy is still running. Find it with the command above.
- **`connection refused`**: the machine answered, and nothing listens there. Wrong port, or the program died.
- **A timeout**: nothing answered at all. Wrong address or a firewall.
- **Private ranges:** `10.x`, `172.16-31.x`, `192.168.x`. Nobody outside can reach them directly.
- **`169.254.169.254`** is where cloud machines hand out their own credentials. A server that fetches URLs for users must never fetch that one.
- `localhost` can also mean IPv6 `::1`. If a server only listens on one of the two, you get "refused" in one tool and success in another.

## DNS {#dns}
keys: domain name, A record, CNAME, TTL, propagation, resolver, dig, nslookup, ENOTFOUND, no such host, hosts file, nameserver
see: net/request, net/ports
docs: MDN: DNS https://developer.mozilla.org/en-US/docs/Glossary/DNS
docs: RFC 1034 https://www.rfc-editor.org/rfc/rfc1034

DNS turns a name into an address, and everyone along the way remembers the answer for its TTL (time to live).

```sh
dig +short example.com          # the answer
dig example.com @1.1.1.1        # ask a particular server
dig +trace example.com          # who is responsible for this name?
```

- **A / AAAA:** name to IPv4 / IPv6. **CNAME:** name to another name. **MX:** mail. **TXT:** proofs that you own the domain.
- **"Propagation" is just old answers running out.** Planning a move? Lower the TTL to 60 s the day before.
- A missing name is remembered too. Create the record before you look it up.
- `no such host` inside a container usually means the wrong service name, not a broken internet.
- **A name can change its answer between your check and your connection.** Security checks have to look at the address you really connect to.

"It's always DNS" is a joke because it's so often true.

## TLS and certificates {#tls}
keys: https, ssl, certificate, self signed, expired, certificate authority, CA, handshake, mtls, encryption, lets encrypt, x509
see: net/request, craft/security
docs: MDN: Transport Layer Security https://developer.mozilla.org/en-US/docs/Web/Security/Transport_Layer_Security
docs: Let's Encrypt: How it works https://letsencrypt.org/how-it-works/

TLS gives you three things: nobody can **read** it, nobody can **change** it, and you know **who** you're talking to. The certificate is the third part.

```sh
openssl s_client -connect example.com:443 -servername example.com </dev/null |
  openssl x509 -noout -dates -subject
```

- A certificate says "this key belongs to this name", signed by an authority your system already trusts.
- **Expired certificates cause real outages at big companies every year.** Renew automatically, and have an alert that doesn't rely on the renewal.
- `self-signed certificate`, `unknown authority`: usually a missing intermediate certificate on the server, or a company proxy in between.
- **Never fix it with `-k`, `InsecureSkipVerify` or `rejectUnauthorized: false`.** You keep the encryption and lose the "who", so anyone in the middle can read along. It always reaches production.
- **mTLS** means the client shows a certificate too. Common between services.
- TLS protects the trip, not the ends. Data is readable on both servers and in their logs.

# HTTP

## HTTP: requests, methods, status codes {#http}
keys: get, post, put, patch, delete, 200, 201, 204, 301, 304, 400, 401, 403, 404, 409, 422, 429, 500, 502, 503, 504, headers, content-type, idempotent, status code
see: api/rest, net/caching, tools/curl, net/cookies
docs: MDN: HTTP https://developer.mozilla.org/en-US/docs/Web/HTTP
docs: RFC 9110: HTTP semantics https://www.rfc-editor.org/rfc/rfc9110

Text goes out, text comes back. Each request stands alone: the server remembers nothing between two of them unless you make it.

**Methods.** *Safe* means it changes nothing. *Idempotent* means doing it twice equals doing it once, so it's fine to retry.

- `GET`: safe, idempotent. Never change data on a GET. Crawlers and previews follow links.
- `PUT`, `DELETE`: idempotent. `POST`: neither. `PATCH`: not guaranteed.

**Status codes worth knowing cold**

- **200** ok, **201** created, **204** done, nothing to say, **202** accepted, still working on it.
- **301 / 308** moved for good, **302 / 307** for now, **304** you already have it.
- **400** malformed, **401** *who are you?*, **403** *I know you, and no*, **404** not there, **409** conflicts with the current state, **422** well-formed but wrong, **429** slow down.
- **500** my bug, **502** the server behind me gave nonsense, **503** not available right now, **504** the server behind me was too slow.

**Reading them fast:** 4xx, change your request. 5xx, look at the server. 502 and 504 come from the **proxy**, so look at the service *behind* it.

A 200 with `{"error": ...}` inside lies to every tool in between. Don't.

## Caching over HTTP {#caching}
keys: cache-control, etag, max-age, no-store, no-cache, cdn, stale, invalidation, immutable, 304, vary, browser cache, hard refresh
see: data/caching, net/http
docs: MDN: HTTP caching https://developer.mozilla.org/en-US/docs/Web/HTTP/Guides/Caching
docs: RFC 9111: HTTP caching https://www.rfc-editor.org/rfc/rfc9111

The fastest request is the one nobody sends.

- **`Cache-Control: max-age=60`**: use it for 60 s without asking.
- **`no-cache`**: keep it, but ask me before you use it. **`no-store`**: don't keep it at all.
- **`private`**: the user's browser only. **`public`**: shared caches may keep it too.
- **`ETag`**: a fingerprint. The client sends it back, and you answer 304 with no body if nothing changed.

**The recipe nearly everyone uses**

- Files with a hash in the name (`app.3f9c.js`): `max-age=31536000, immutable`. A change gets a new name.
- The HTML that points at them: `no-cache`.

**The dangerous mistake.** A page with someone's data, without `private`, behind a shared cache. The next visitor sees the first one's account. Personal data gets `private` or `no-store`.

## Cookies, origins and CORS {#cookies}
keys: cors error, access-control-allow-origin, same origin policy, csrf, session cookie, httponly, samesite, secure, preflight, options request, xss, credentials, blocked by cors policy, dns rebinding
see: api/auth, craft/security, net/http
docs: MDN: CORS https://developer.mozilla.org/en-US/docs/Web/HTTP/Guides/CORS
docs: OWASP: CSRF prevention https://cheatsheetseries.owasp.org/cheatsheets/Cross-Site_Request_Forgery_Prevention_Cheat_Sheet.html

An **origin** is scheme + host + port. `localhost:3000` and `localhost:8080` are two origins.

**The same-origin rule:** a page may *send* requests to other origins, but its script can't *read* the answers. CORS headers are how a server says "that page may read mine".

- **CORS is enforced by browsers, to protect their users.** `curl` ignores it. It doesn't protect your API from anyone else.
- So the fix is always on the **server** being called. Or use a proxy on your own origin.
- For anything beyond a simple request, the browser asks first with `OPTIONS` (the *preflight*). Your server has to answer it.
- `Access-Control-Allow-Origin: *` doesn't work together with cookies. Name the origin. Don't echo back whatever was sent.

**Session cookies:** `HttpOnly` (scripts can't read it), `Secure` (HTTPS only), `SameSite=Lax` (not sent along with most requests from other sites).

**Your local server is reachable from every website you have open.** A page can post to `localhost:8080` even if it can't read the answer. Check the `Origin` header, or use Go's `http.CrossOriginProtection`. MCP servers need exactly this.

## Streaming: SSE and WebSockets {#streaming}
keys: server sent events, websocket, long polling, real time, eventsource, last-event-id, push, live updates, chunked, text/event-stream, token streaming
see: net/http, api/mcp, net/proxies
docs: MDN: Server-sent events https://developer.mozilla.org/en-US/docs/Web/API/Server-sent_events
docs: MDN: WebSockets API https://developer.mozilla.org/en-US/docs/Web/API/WebSockets_API

Three ways to get news from a server:

- **Polling:** ask every few seconds. Boring, works everywhere. Start here.
- **SSE:** one HTTP response that never ends. Server to client only. The browser reconnects by itself and sends `Last-Event-ID`, so you can continue where it stopped. This is how chat models stream words.
- **WebSocket:** both directions, its own protocol. For games, shared editing, chat. You write the reconnecting yourself.

An SSE message is plain text with an empty line at the end:

```text
id: 42
event: tool.completed
data: {"tool":"search","ms":120}

```

**Traps**

- **Flush** after each message, or it sits in a buffer.
- Proxies buffer too, and close quiet connections. Send a comment line (`: ping`) every 15-30 s.
- Over HTTP/1.1 a browser allows about six connections per host. Six open tabs with SSE and the site stops loading. HTTP/2 fixes it.
- Every client is an open connection. A restart brings them all back at the same moment.

# When it goes wrong

## Timeouts, retries and backoff {#timeouts}
keys: retry, exponential backoff, jitter, circuit breaker, deadline, thundering herd, retry storm, hang, idempotency, 429, retry-after, resilience
see: api/idempotency, go/context, data/queues, craft/failure
docs: AWS Builders' Library: Timeouts, retries and backoff https://aws.amazon.com/builders-library/timeouts-retries-and-backoff-with-jitter/
docs: Google SRE: Addressing cascading failures https://sre.google/sre-book/addressing-cascading-failures/

**Every call over a network needs a timeout.** The default is often "forever". One slow service then fills up all your workers, and your healthy service is down too.

**After a timeout you don't know what happened.** The request may never have arrived, or it worked and the answer got lost. So only retry what is safe to do twice.

**A good retry**

- Only for problems that may pass: timeouts, 429, 502, 503, 504. Never for a 400.
- Wait longer each time: 100 ms, 200, 400... up to a limit.
- **Add randomness (jitter).** Otherwise a thousand clients come back in the same instant.
- Give up after a few tries, and respect `Retry-After`.
- Retry in **one** layer. Three layers with three tries each make 27 requests, just when the service is struggling.

**Budgets.** If the user waits at most 2 s, pass the remaining time down with the call. Work nobody is waiting for any more is waste.

A **circuit breaker** stops calling a service that keeps failing, answers with an error straight away, and tries again a little later. It protects both sides.

**In conversation:** "What happens if this call hangs?" is a good question to ask in any design review.

## Proxies, load balancers and CDNs {#proxies}
keys: nginx, reverse proxy, load balancer, health check, x-forwarded-for, sticky session, cdn, gateway, stateless, horizontal scaling, 502 bad gateway, caddy
see: net/http, net/caching, data/scaling
docs: MDN: Proxy servers and tunneling https://developer.mozilla.org/en-US/docs/Web/HTTP/Guides/Proxy_servers_and_tunneling
docs: nginx: Load balancing https://nginx.org/en/docs/http/load_balancing.html

A **reverse proxy** stands in front of your servers. It ends TLS, spreads the load, and hides what's behind it. A **CDN** is a cache close to the users.

- **Stateless servers are what makes this work.** If any copy can answer any request, you add copies when it's busy and lose one without anyone noticing. Keep sessions in a shared store or in the request, not in one process's memory.
- **Health checks:** *alive* ("restart me if not") and *ready* ("send me traffic") are two questions. If "alive" also checks the database, a database hiccup restarts every healthy server.
- **The client's address** arrives in `X-Forwarded-For`, because the connection now comes from the proxy. Anyone can send that header, so trust only the part your own proxy added.
- **Timeouts have to nest.** If the proxy gives up after 30 s and your server after 60, users see a 504 while your server works on for nobody.
- For streams, switch the proxy's buffering off.
