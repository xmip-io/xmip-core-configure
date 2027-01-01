# The Xmip Application

A **Xmip Application** is an integration as a developer designs it: its
routes, and later its transforms and Work Processes, drawn once and deployed to
whichever nodes run it (ADR-0064, `doc/terminology.md`). It is TOML in the
repository (ADR-0031), diffed, reviewed and merged like code. The Route view
of the VS Code designer is a view of this text; a developer may edit either,
and the other follows.

Developers author it among the sections of the cluster's one `cluster.xmip`,
as a `[[xmip_applications]]` entry, and nowhere else (ADR-0064 and
ADR-0031, amendments 2026-10-03;
[`cluster-configuration.md`](cluster-configuration.md)); the slice gives it
to the nodes that bind it, and `parse_application` is its one reading.

The Application holds the design and nothing of an environment. Addresses,
secrets and which node takes what are the node's, in its **binding**
(`node-configuration.md`, *Binding a Xmip Application*). What it may say
is what a piece of its work requires of a node's environment: a Receive
Location, Work Process or Send Port may name in `requires` the **Node
capabilities** a node must declare to take it — `["firewall-party-x"]`,
`["approval-module"]`, words naming what the node's environment gives it,
each lowercase letters, digits and hyphens — and only a node serving its
stage and declaring each of them takes it, where an environment places the
work (`cluster-configuration.md`, *Placed by what each node declares*;
ADR-0056, amendment 2026-11-24). Never a node's name: a Subscription
filters on what a Message holds, never on a node.

## The shape

From `module/platform/configure/src/application.rs` (`XmipApplication`) and
`port.rs`:

- **`name`**: the developer's name for the integration, what a binding
  names it by. Required.
- **`[[xmip_applications.receive_ports]]`**: the Receive Ports, by `name`.
  A Receive Port keeps Message creation and Publication
  (`runtime-model.md` section 6).
- **`[[xmip_applications.receive_locations]]`**: where Messages enter: a
  `name`; the `receive_port` it belongs to, which the Application declares;
  and its `depth`, `transfer`, `light` or `context`, which decides how far
  the receive gates read (`runtime-model.md` section 7). A Location without
  a Port, or without its depth, is refused (ADR-0031, amendment
  2026-10-01). Every Receive Location answers its caller: a result code, or
  a response Message where a Work Process composes one. It may name
  the `correlation` its Streams are spread over; one that names none goes
  one Stream at a time, end to end, keyed by its own name (ADR-0024 and
  ADR-0066, amendments 2026-10-22). A Receive Port may name one too. It
  may name the Node capabilities it `requires`, as a Work Process and a
  Send Port may.
- **`allow_large_message`**, on a Receive Port, a Receive Location and a
  Send Port, `false` where it says nothing: whether it takes large
  Messages, over the node's ceiling (`[tuning] whole_chunks`,
  `node-configuration.md`). A Receive Location takes them only where it
  and its Port both say so; a Send Location takes its Send Port's switch,
  and a Send Port Group takes them where every Port it holds does. Off, a
  Location refuses a large Message in words before its sender is told, and
  no large Message matches a Port that takes none: one nothing takes is a
  Dead Message saying why. On, the Location or Port streams a Message
  whatever its size, in the node's large lane, and a node refuses to
  start it where a step it configures must hold a Message whole — a
  Receive Location whose transport takes a Message whole, a Correlation
  keyed on its content, a Send Location whose transport gathers. Routing
  reads nothing of a large Message's content: a filter on it declines,
  saying why (`runtime-model.md` sections 3 and 9;
  ADR-0018, amendment 2026-12-03; the owner, 2026-12-02: *What if we would
  have a switch, like Allow Large Message. Such a switch would allow large
  messages*).
- **`[[xmip_applications.work_processes]]`**: the Work Processes a
  Subscription may route to, by `name`, each naming the `correlation`
  its Messages pass it by where it names one. Its flow is a compiled Work
  Process unit the node's `[[work_processes]]` names by `module` and `unit`
  (ADR-0066, amendment 2026-10-22).
- **`[[xmip_applications.send_ports]]`**: where Messages leave: a `name`,
  and its policy (`runtime-model.md` section 10, the same amendment):
  `send_locations`, its Send Locations by name, tried in order;
  `retry = { attempts, backoff }` on the active Location, the backoff a
  duration such as `5s`, built as the retry guard the node's program links
  (ADR-0048, amendment 2026-11-14); `failover`, `next` or `none`;
  `correlation`, the cluster's set its Messages pass it by, one at a time
  per key; `party`, the Party whose `send` identities its Send
  Locations present where they name neither a secret nor a Party of their
  own (`presenting.rs`; ADR-0019 clause 3, amendment 2026-12-03); and
  `encoding`, what text leaves in where its Send Location names none
  (`encoding.rs`; ADR-0038, amendment 2026-12-29).
- **`[[correlations]]`**, once for the cluster, beside the Applications:
  a `name`, the `keys` that make a key — `receive-location`, `receive-port`,
  `work-process`, `send-port-group`, `send-port`, `journey.origin`,
  `journey.subscription`, `journey.previous`, `journey.send_port`,
  `journey.depth`, a context property a Subscription adds, `journey.Region`, or what the Xmip Message or its Xmip Stream has by the name a filter
  reads it by, `message.Client`, — and `on_failure`, `block` where it says nothing, or `skip`.
- **`[[xmip_applications.send_port_groups]]`**: Send Ports a Subscription
  reaches together: `name` and `send_ports`, the names of the Send Ports it
  holds; and `correlation`, the cluster's set its deliveries pass it by:
  one delivery per key at a time, its key held until every member Send
  Port has succeeded or failed, then let go, or held behind a failure
  where the set blocks (ADR-0024, amendment 2026-10-27); `party`, the
  Party its Send Ports' Locations present where neither they nor their Port
  name one; and `encoding`, what text leaves in where neither names one. Every
  Send Port or Group reaching one Send Location names the same Party, or none
  does; the Groups one Send Port is in name the same encoding, or none does.
- **`[[xmip_applications.subscriptions]]`**: what each published Message is
  offered to. Each is `route`'s own Subscription, not a copy of it: an `id`;
  a `destination`, one of `{ work-process = "…" }`, `{ send-port = "…" }` or
  `{ send-group = "…" }`; and a `filter`, one line of Xmip's expression
  language (`xmip-core-expression`, ADR-0066), as Rust writes it: what the
  Xmip Message has, `message.Amount`, and what its Xmip Stream had,
  `stream.file.name`, compared with text in double quotes, numbers and
  `true`/`false`. A Xmip Subscription's filter reads no `journey`: the Xmip Journey is
  opened once the filter has matched. In TOML single quotes around the line
  leave its double quotes as they are. `"true"` is everything published. The filter is
  compiled as the Application is read: one that does not parse, or compares
  a value with the wrong kind, refuses the Application, and so the node
  that binds it as it starts.

Every list may be left out and reads as empty. A key the Application does
not define, and a word a key does not have, are refused, so a misspelled
list is a problem the developer sees rather than a part of the design that
silently went missing.

## An example

```toml
# The orders integration: orders arrive by file drop and by HTTP, large ones
# go to approval, and every other order reaches billing and the ledger.
[[xmip_applications]]
name = "Orders"

[[xmip_applications.receive_ports]]
name = "Orders"

[[xmip_applications.receive_locations]]
name = "OrdersDrop"
receive_port = "Orders"
depth = "context"

[[xmip_applications.receive_locations]]
name = "OrdersApi"
receive_port = "Orders"
depth = "context"

[[xmip_applications.work_processes]]
name = "Approval"

[[xmip_applications.send_ports]]
name = "Billing"
retry = { attempts = 3, backoff = "5s" }
correlation = "PerParty"

[[xmip_applications.send_ports]]
name = "Ledger"

[[xmip_applications.send_port_groups]]
name = "Books"
send_ports = ["Billing", "Ledger"]

[[xmip_applications.subscriptions]]
id = "large-orders"
destination = { work-process = "Approval" }
filter = 'message.MessageType == "Order" && message.Amount > 1000'

[[xmip_applications.subscriptions]]
id = "orders"
destination = { send-group = "Books" }
filter = 'message.MessageType == "Order" && !(message.Amount > 1000)'
```

A value that is not there is *unknown*, never a silent false: an order with
no `Amount` matches neither Subscription, and each says why it declined
(`nothing promoted Amount`).

## What makes a design unsound

`XmipApplication::problems` says it, one sentence each, and
`xmip_validate_v1` reports it for every surface — the VS Code extension,
`xmip validate`, `Test-XmipNodeConfiguration` — with the binding that binds
it, at startup phase 3:

- an Application, or any part of it, without a name;
- a name declared twice in one list, or a Subscription id used twice;
- a Receive Location without its `receive_port`, naming one the Application
  does not declare, or without its `depth`;
- a Receive Location that takes large Messages at a Receive Port that
  takes none;
- a retry of no attempts or a backoff that is not a duration, and a Send
  Location named empty or twice;
- a `requires` that is not Node capability words, each lowercase letters,
  digits and hyphens, none twice;
- a Send Port Group holding a Send Port the Application does not declare;
- a Subscription routing to a Work Process, Send Port or Send Port Group
  the Application does not declare.

## What the runtime holds of it

The execution tree a node builds as it starts holds what its bindings give
it: the Receive Ports its bound Receive Locations are at, each Location
with its depth, and the Send Ports it takes with their
policy (`configure::Bound`, the runtime's `ExecutionTree`; ADR-0031,
amendment 2026-10-01).

## The designer's view of it

The cluster designer asks xmip-core-operate's library, whose designer reads
the file through this crate (`xmip_operate.h` section 10; its
`src/design/views.rs` and `src/design/view_edit.rs` over the cluster's
file; ADR-0064, amendment 2026-11-16). Its Receive Port view lists each Application's
`[[xmip_applications.receive_ports]]` and adds one there; its Receive
Location and Send Port views show the keys above, each edited in place. The
Route view:

- **The routes** (`src/design/routes.rs`): the Application as a graph — Receive
  Locations, Subscriptions, Work Processes, Send Port Groups and Send Ports,
  each with its place along the route; every Receive Location *publishes*
  to every Subscription, a Subscription *routes* to its destination, and a
  Send Port Group *gathers* its Send Ports.
- **A filter** (`src/design/filter.rs`): its line and its rows — a view of the
  compiled expression, never a second grammar. A row is a property (the
  left side, in the language, usually a name), an operator (the language's
  own: `==`, `!=`, `<`, `<=`, `>`, `>=`, `starts_with`, `ends_with`,
  `contains`, `matches!`, `is_some`, `is_none`) and a value with the kind it
  is read as (`text`, `integer`, `decimal`, `boolean`, or `expression` for a
  value written in the language, such as another name or what a `matches!` is
  one of), gathered in
  `and` and `or` groups with `not` around any part. The designer writes a
  filter only when it edits one, in the canonical form, which reads back
  to the same rows and writes again byte for byte; a line written by hand
  is never reformatted by reading it.
- **An edit** (`src/design/edit.rs`): declare a Receive Location, a Work Process or a
  Send Port; add a Subscription routing to a target; set a Subscription's
  filter; connect a Subscription to another target. The edit changes the
  lines it touches and leaves every comment, order and layout elsewhere as
  it was.
