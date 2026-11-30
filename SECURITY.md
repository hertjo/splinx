# Security

## Reporting a problem

Please don't open a public issue for a security problem. Report it privately through GitHub instead:
**Security › Report a vulnerability** on this repository. You'll get an answer within a week.

Useful to include: the Splinx version or commit, your platform, the steps or a file that triggers it, and what
an attacker could do with it.

## What counts

Splinx reads files and messages from outside, so these are in scope:

- a document, SVG, PDF, EPS, image or 3D file that crashes the app, hangs it or runs code;
- the control channel (`splinx --control`) or `splinx-cli serve` doing something a local web page or another
  user on the machine shouldn't be able to make it do;
- the MCP server or a plug-in escaping its limits (files, network, memory);
- the Agent panel's agent doing something that should ask first without a card: reading or writing a file
  outside its working folder, running a shell command or Python, using the network, installing a plug-in, or
  answering its own permission request. What it may do without asking is listed in the docs
  (the agent setup page, "What the agent can see and change") and in `crates/engine/src/agent_permissions.rs`.

The control channel and the MCP server are meant for your own machine. They listen on `127.0.0.1` only.

## Supported versions

Fixes go into the latest release and `main`.
