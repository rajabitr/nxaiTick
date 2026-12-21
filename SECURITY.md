# Security policy

## Reporting a vulnerability

Please report a vulnerability privately, not in a public issue or pull request.

Use GitHub's private vulnerability reporting on this repository: open the **Security** tab, choose **Report a vulnerability**, and describe the problem. Include the version or commit, the platform, and the smallest input or steps that show it. Only the maintainers can see the report.

We will acknowledge a report within 7 days, tell you whether we accept it as a vulnerability, and keep you informed until a fix is released. We ask for 90 days from your report to fix it before you make it public, and we will credit you in the release notes if you wish.

## Supported versions

| Version | Supported |
|---|---|
| The latest minor release | Security fixes and bug fixes |
| The previous minor release | Security fixes, for 6 months after the next minor release |
| Anything older | No fixes; upgrade |
| Versions before 0.1.0 (unreleased commits) | No fixes |

The versioning rules are in [docs/versioning.md](docs/versioning.md).

## What is in scope

- **The core and its parsers.** The core reads bytes only from its host: commands, bars, drawing JSON and saved layouts. A host is trusted to be the application's own code, but the data it forwards, such as a feed's response, a saved layout or an imported drawing file, may come from elsewhere. A crash, a hang, an out-of-bounds access or an unbounded allocation reachable from such bytes is in scope. The core forbids `unsafe` code except on the attribute that exports a function in `nxt-abi`.
- **Data feeds.** The adapters in `@nxai/tick` that talk to Binance, Hyperliquid, UDF servers and CSV files: how they parse responses, how they handle a hostile or malformed server, and whether they ever send data the application did not ask them to send.
- **The WebView bridge.** In `@nxai/tick-react-native` the chart page runs in a WebView and may call only the chart methods on a fixed whitelist (`packages/tick-react-native/src/page-runtime.ts`); any other call is refused. A way to call a method that is not on the whitelist, to run script from message data, or to make the page load content from the network is in scope.
- **The packages.** Anything that lets a published package run code or read files at install time.

## What is out of scope

- A host application that passes unsafe values on purpose, for example HTML from a user inside a label it builds itself.
- Problems in third-party exchanges, in a browser or in a WebView.
- Denial of service by sending an enormous but valid series to a chart; the size limits are a host decision.
- Reports that need a modified build of the library.
- Trading losses. nxaiTick draws charts and simulates trades; it does not hold money or place real orders.
