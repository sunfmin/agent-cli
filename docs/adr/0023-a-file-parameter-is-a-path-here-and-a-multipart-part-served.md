# A file parameter is a path here and a multipart part served, its limit declared once

A command that takes a file, a photo to recognize, is one command locally and over HTTP, and `handle` takes the same value either way: `agent_cli_runtime::File`, its bytes, its name and its content type. Locally it is `--photo <path>`, a clap field of type `FileArg`; served, the body is `multipart/form-data`, the `Request` as the part `request` and the file as the part its parameter names, so a client another tool generates from `help openapi` (a Swift one) sends what a browser form or `curl -F` sends.

In the `Request`'s JSON a file is the name of its part. `serve::call` serializes the `Request` and collects each file it serializes, to send as its part; the server reads the parts, then gives each to the file that names it as the `Request` is deserialized. Both hand-offs are scoped to one thread and one call, so a tool's `Request` derives `Serialize` and `Deserialize` as before, and a file serialized anywhere else, as for an operator's audit, is written as what it is, `{part, name, content_type, bytes}`, `bytes` its length, never its content.

`Api` finds a command's file parameters in the clap tree, by their value parser, the way it finds its paths: nothing lists them twice.

The tool declares how large a file may be once, a constant of its core, which its binary reads a path with and its `Api` serves with (`files_up_to`). Locally a larger file is refused before it is read; served, before a byte of the body when its length says so, else as soon as the server has read past the limit, a chunk at a time: `too_large`, 413. The `Request`'s JSON, as a part or a whole body, is at most 1 MiB.

## Considered Options

- **The file inside the JSON, base64**: one body shape, but a third larger, held whole to parse, and not what a form or a generated multipart client sends.
- **A trait the tool implements to list its `Request`'s files**: no thread-scoped hand-off, but every tool writes and keeps in step a list its types already say.
- **`handle` taking the files beside the `Request`**: a second signature for one command, and the local run would build the same list by hand.
- **One limit on the whole body**: a file just under it locally would be refused served, by the bytes of the request beside it.

## Consequences

A stream or a job takes no file: a stream's input is its upload, and a job's request is kept in its store. The server reads what is left of a refused body before it closes the connection; a client that stops sending at the 413 ends that.
