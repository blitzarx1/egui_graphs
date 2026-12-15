# egui_graphs: working on it for tf

Rules for an agent that changes this repository. The branch `v1` is the default branch for the work
that comes from [tf](https://github.com/blitzarx1/tf): cut a feature branch from `v1` and merge it
into `v1`, never into `main`; the merge into `v1` happens when the owner chooses it. `main` is not
touched. `v1` leads to the first stable tag
of `egui_graphs`, which is posted together with the first stable version of tf.

## the contract

`egui_graphs` is a separate, abstract graph visualization package. tf is the use case that finds
what it lacks; it is not a part of it.

* no tf struct, name, state, file format or behaviour enters this repository: no tasks, no `tf.md`,
  no "done" or "blocked" in the code, the docs, the examples or the tests;
* a change is a generic feature or a fix, judged by one question: would another graph application
  want this? If the answer is no, it lives in tf (`live/` crate), not here;
* the tf mapping (a task to a node, a link to an edge, a state to a colour) is written in tf with
  the public api of this crate; if the api is not enough, extend the api, in general terms.

## what tf needs to find out before v1

Things the use case asks of a graph widget; each becomes a generic feature or a decision, with its
own branch and merge request:

* styling of a node and of an edge by data supplied by the caller, and a highlight set with a dim
  for the rest;
* focus: pan and zoom to fit a set of nodes, on request of the caller;
* layout of a directed acyclic graph that reads in the direction of its edges, stable between
  updates, so that a changed graph does not jump;
* updating the graph in place from outside (a changed set of nodes and edges) keeping positions;
* a clean wasm build, with a web example that does not depend on the demo crates;
* api polish: names, defaults, docs, the removal of what nothing uses.

Record the decisions and the gaps found here, in general terms, as the work goes.

## working

* build and check: `cargo clippy --workspace --all-targets` and `cargo test --workspace`; the
  lints are strict (`pedantic` is denied);
* the web demo is `crates/demo-web`; a native example is in `crates/egui_graphs/examples`;
* version and breaking changes: before the stable tag there is no backward-compatible code and no
  deprecation shims; change the api directly and update the examples and the demo.
