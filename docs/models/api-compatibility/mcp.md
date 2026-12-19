# MCP: calls by name

This page is part of [API compatibility](../api-compatibility.md): the rules for
one ecosystem.

An MCP server's surface (`mcp-server`) has no official rules: a client calls its
tools and prompts by name, so the `mcp` rules compare parameters by name and
their JSON Schema types by assignability, as TypeScript's rules do. The facts
and every rule are in
[API compatibility: MCP servers](../api-compatibility-mcp.md).
