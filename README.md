# xmip-core-configure

[Promote an Integration between environments](doc/integration-promotion.md)

Reads and validates Xmip's configuration and turns it into the typed
configuration the runtime runs by. It interprets configuration; it neither
runs it nor keeps durable state.

The shapes are documented beside the code:

- [`doc/cluster-configuration.md`](doc/cluster-configuration.md): the
  cluster's one file, `cluster.xmip`, and how it is sliced, signed and
  placed.
- [`doc/node-configuration.md`](doc/node-configuration.md): a node's
  document, section by section.
- [`doc/application.md`](doc/application.md): the Xmip Application a
  developer designs.

## A node's document

`XmipConfigurationDocument` is the one model of a node's configuration in
the estate, read by `parse_toml`. `XmipApplication` is the Xmip Application
a developer designs (ADR-0064), a section of the cluster's one `cluster.xmip`,
`[[xmip_applications]]`, read by `parse_application` and checked by
`problems`; its Subscriptions are `route`'s own, never modeled again. A
node's configuration binds the sections it runs in `[[applications]]`, and
`bind` joins the two into what one node runs: the Locations its bindings
give it, the Receive Ports they are at, the Send Ports they are, and every
Subscription of every bound Application.

An Application's Receive Ports are `[[receive_ports]]`, and each Receive
Location names its `receive_port`, refused without one, and states its
`depth` (`transfer`, `light`, `context`); a Send Port states its policy —
`send_locations` tried in order, `retry = { attempts, backoff }`,
`failover` (`next`, `none`) and the `correlation` its Messages pass it by —
and a Receive Location, a Receive Port and a Work Process may name a
`correlation` too, declared once for the cluster in `[[correlations]]`
(`correlation.rs`, its keys and `on_failure`, `block` or `skip`; `port.rs`;
ADR-0031, amendment 2026-10-01; ADR-0024 and ADR-0066, amendments
2026-10-22). A Receive Port, a Receive Location and a Send Port say whether
they take large Messages, over the node's ceiling (`allow_large_message`,
off by default; a Location takes them only where its Port does too, and a
Send Port Group where every Port it holds does — `port.rs`, `binding.rs`;
ADR-0018, amendment 2026-12-03). A Work Process names its compiled flow by
`module` and `unit`. Each is a problem of the Application, refused at
startup phase 3, and held in the runtime's execution tree. An operator who
opens a Subscription is shown its entry as the file says it,
`subscription_entry`, read from the configuration's text with its layout
and comments (ADR-0013, amendment 2026-09-30).

The runtime builds its execution tree from the node's document and what
`bind` answers, and every surface validates a node's document or a
cluster's file through the runtime's `xmip_validate_v1`, which reads it
here and tells the two apart by the `[nodes]` table (`document_kind`). A
Location is entered by its address alone: `address` has no default, so a
document without it is refused, and the scheme it is entered with chooses
the transport — a path or `file://`, `ftp://` or `ftps://`,
`sftp://user@host`, `http://` or `https://` — read once by
`ConfiguredLocation::scheme` (ADR-0064, amendment 2026-10-28). A Receive
Location, Send Port or Send Location starts unless its `start` says
`false`, when it is known and not started, which every surface shows as
`NOT_STARTED`, "not started: the configuration says false". A Work
Process's `required_modules` and `extensions` default to empty (ADR-0031,
amendment 2026-09-24).

A Location's `encoding` names the encoding its text is in on the wire, by a
name `codec::encoding` knows; another is refused. A Send Port and a Send Port
Group may name one too, for the Send Locations that name none, and
`encoding::leaves_in` is the one rule that says which a Message leaves in
(ADR-0038, amendment 2026-12-29).

A Location's `settings` and `contract_settings` tables are held to the
declaration their technology makes of them (`location_problems`, ADR-0064
amendment 2026-09-26): unknown, other-side, wrong-kind and missing required
settings are refused, each naming the technology and the setting. Which
settings there are is never this crate's — the shape is `xmip-core`'s
`settings`, each declaration its technology's, and the caller hands over
the declarations it carries.

## Parties, and what a Location presents

A Receive Location's `accept` is the closed set it authenticates (ADR-0019
clause 1, `Accept`): the mechanisms, and the Parties by their `[[parties]]`
names, a name none declares a problem the binding reports
(`party::accepted_problems`); it is refused on a Send Location. Each Party
is written with its `id`, a UUIDv7 minted once with it
(`PartyConfiguration::new`, `party::mint`; the designer's `AddEntry` mints
it for a Party it adds), and each identity with its `mechanism`, its
`purpose` — incoming (`receive`), outgoing (`send`) or `both` — and its `value` (`PartyIdentity`; the
owner, 2026-10-19), a `send` identity with the `secret` it presents, by
name; a Party without an id, or with one that is not a UUIDv7 or is
another's, and a `send` identity without a secret or a `receive` one with
one, are problems the binding reports in words (`party::problems`). A
running node builds its Parties from these and resolves a verified
identity there (ADR-0019, amendment 2026-11-06).

A Send Location presents its own `secret` or the Party its `party` names,
never both; naming neither, it presents its Send Port's `party`, then its
Send Port Group's, then Xmip's own certificate. `presenting::presents` is
the one reading, which the runtime resolves each Send Location by as its
node starts and every surface shows; Send Ports or Groups reaching one Send
Location that name different Parties, a Receive Location naming a `party`,
and a Party that holds no `send` identity are refused in words
(`presenting::problems`; ADR-0019 clause 3, amendment 2026-12-03). The
Party a level names is also the one the Send Location delivers to, whoever
presents: `presenting::delivers_to` reads it the same way, past a
Location's own secret, and `presenting::ports_delivering` reads it for
every Send Port of the Applications; a node draws that Party by its name
(ADR-0052, amendment 2026-12-09).

## What a node keeps of its own

`[retention]` says how long a Storage node keeps its audit at least, and the
archive it goes to then (`retention.rs`; ADR-0040, amendment 2026-12-28).

`[store]` names the key store an embedded Storage node's records are
sealed under and where that keeps its keys (`store.rs`), `[service]
short_name` the cluster's short name every surface shows
(`service::short_name`; ADR-0028, amendment 2026-11-28), and `[service]
data` the node's data directory. The engines are no node's choice, and
`[store] engine` and `[store] place` are refused as unknown keys; the
defaults are in [`doc/node-configuration.md`](doc/node-configuration.md).

The files a node keeps of its own are in its default data directory, found
from the configuration's place alone and never from what a slice says
(`service::kept_at`): its pin, `<stem>.pin.toml`, and its active
configuration, `<stem>.active.xmip` (`signed::pin_at`, `active_at`, `Pin`;
ADR-0031, amendment 2026-11-12); and the number of its latest start,
`<stem>.start.toml` (`start::start_at`, `start::Start`; ADR-0056, amendment
2026-11-20), which each start is numbered above. Their names and forms are
here; the runtime writes them.

A configuration document's TOML is read, written and one key of it set in
place here, once, for the runtime and every surface (`document.rs`: `read`,
`write` and `set`, the comment trailing a value kept with it; ADR-0031,
amendment 2026-11-17). xmip-core-operate exports them as
`xmip_document_read_v1`, `_write_v1` and `_set_v1` (`xmip_operate.h`
section 27), so the .NET surfaces' own documents, the Desktop's preferences
and the estate's tooling's `cluster.xmip` are read by the reader a node
reads with; no surface keeps a TOML parser of its own.

`[storage]` (`storage.rs`) lists the Storage nodes a node without the role
reaches Xmip Storage at, and `[runtime]`, `[administration]` and `[audit]`
with `[storage.database]` (`database.rs`) say what each data domain is
kept on; an address without its port, a storage or a connection Xmip
Storage does not read, a Storage node named twice and one database named
for two domains are refused in words.

## The cluster's file

A cluster's configuration is one `cluster.xmip`: its shared sections once and
each node's under `[nodes.<name>]`, and `slice` is the one slicing of it
into a node's document, the node's value winning (`cluster/sliced.rs`; ADR-0031,
amendment 2026-10-03). Every slice lists every node the file declares in
its `[service] nodes`, derived from `[nodes]` and never written by hand:
the only names the cluster's authority issues a node's certificate to and
Xmip Storage admits as a node (`ServiceConfiguration::cluster_nodes`;
ADR-0034, amendment 2026-12-06). The file names its cluster: its `[service]
cluster_name`, or, where it declares none, its `[service] short_name` — one
rule, `cluster::cluster_name`, which every reader asks, Rust to Rust and the
operator surfaces through `xmip_cluster_views_v1`'s `cluster`.
`slice_named` refuses a slice for another name, and a node's slice always
carries `cluster_name`. Its Xmip Applications are sections of it,
`[[xmip_applications]]` (`section.rs`, ADR-0064 amendment 2026-10-03), and
nowhere else: a binding binds the section of its name, and the slice gives
a node the sections its bindings name. The slice also lists, under the
node's `[operate] observers`, every node the file declares with the
monitoring role, by the subject its node certificate carries, `CN=<node>`,
so a monitoring node reads each member as an Observer — one rule, read from
the roles and never a name, for every environment that writes a node's
configuration (`observers.rs`; ADR-0009, amendment 2026-11-13).
`parse_toml` refuses a cluster's file, and `document_kind` tells it apart,
so `xmip_validate_v1` validates it node by node.

A node's top-level `roles` is the role words its cluster's
`[nodes.<name>] roles` declares, as the slice gives them; their parse is
`node::NodeRole`'s, and only a node declaring `storage` keeps Xmip Storage
itself (ADR-0056, amendment 2026-10-20). Its top-level `capabilities` is
the Node capabilities its `[nodes.<name>] capabilities` declares, read by
`node::Capability::node_capabilities` (amendment 2026-11-24). A cluster's
shared top declares neither: the editor's keys (xmip-core-operate's
`design::keys`) offer `roles` and `capabilities` under a node's own table
alone. `cluster::nodes`, `roles` and `capabilities` answer the nodes in the
file's order, read from the document (`document::keys`).

Where an environment writes no bindings by hand, `placed` writes them —
the one placement the System Tests' run and `xmip-service --slice --bind`
share (`placed.rs`; ADR-0056, amendment 2026-11-13). Each piece of work
requires its stage served (`Placed::requirement`, a `node::Requirement`):
a Receive Location the receive stage, a Send Port the send stage, a Work
Process the process stage, and the Node capabilities its `requires` names
(`port::REQUIRES`), matched against what each node present declares
(`cluster::capabilities`: its roles, read by `node::NodeRole::declared` in
`cluster::roles`, and its Node capabilities, `online` among them where it
may reach the internet; ADR-0056, amendment 2026-11-24). A Receive Location
or Send Port goes to the one node `xcluster::place`'s rotation gives it, in
the file's order, one rotation for each requirement, a Work Process to
every node satisfying it (`xcluster::every`), bound as
`[[applications.work_processes]]` by its name and node; `bind` gives the
node each it runs as its design's `module`, `unit` and settings, started
(`Bound::work_processes`). Work no node present satisfies is refused in
words naming the requirement, every node considered and the work, never
left unplaced.

Four readings of a cluster's file whole are what the Resilience,
Security and Dependency Reports present (ADR-0072 and ADR-0022, amendments
2026-12-09), each called by the report crate and never copied.
`placed::running::runs` says where each piece of work runs: on the node
its binding names where the file binds its work by hand, else where the
one placement puts it, with the work no node takes and why
(`placed::placing`, `placed::refused`). `redundancy::of` gives how many
of each part stand: each role with the nodes declaring it, the Storage
nodes `[storage] nodes` lists, each piece of work with the nodes able to
take it and those it runs on, and each Send Port's Send Locations with its
failover. `residence::of` gives the identity contexts each node's work runs
under, the mechanisms handed in, for `xcore::Residency` to evaluate
ADR-0022's clauses 3 and 4 on, with the work whose context the file does
not say and why (`residence::Why`). `dependency::of` walks each
Application: everything it connects, each connection, and each gap
(`dependency::Gap`) — a design its node refuses, work no node takes, a
step no Subscription routes to, a module a Work Process's node is not
given, a Party that presents nothing.

The designer's view of an Application and of the cluster's file, and every
edit it makes, are xmip-core-operate's `design`, reached by the VS Code
extension's language server and the Operation Desktop through its library
(`xmip_operate.h` section 10; ADR-0064, amendment 2026-11-16); the desktop
editor is a view over the same document and keeps no model of its own.

## Compiled units

Prepare, Promote, Demote and Transformation are calls to compiled units
(ADR-0066, amendment 2026-10-22; `step.rs`, `modules.rs`): a Module's
manifest declares its units (`abi::ModuleUnit`: a name, a capability, the
stages it serves in `xmip-core-node`'s stage words, `offline = true`, and
its settings), `[[preparation_steps]]`, `[[promotions]]`, `[[demotions]]`,
`[[transformations]]` and `[[debatches]]` — in a node's document and in an
Application — call one each with settings, and a Port or Location attaches
calls by name, `prepare`, `transform`, `promote` and `debatch` on receive
and `demote` on send (ADR-0066, amendment 2026-10-27). The standard module,
`xmip`, is known here without a `[[modules]]` entry (`standard.rs`).
`step::problems` refuses, in words, a module or unit not declared offline,
a module or unit nobody declares, a unit of another capability, settings
its unit's declaration refuses, an attachment naming nothing, and a unit
attached at a stage it does not serve. A node opens every attached call as
it starts, and refuses to start where one does not open.

## Tuning and the test cluster

`[tuning]` holds every outward and hardware assumption a node runs by; its
keys, bounds and defaults are the runtime's declaration (`tuning::TUNING`).
With the `test-support` feature, `fixture::test_cluster` reads the
Reference Environment,
`test/core/system-test/configuration/Common Recommended Environment.xmip`: the
one place a test takes a cluster's or a node's name from. A test of two
clusters takes the second's name from `TestCluster::other`, derived from the
Reference Environment's name, with no file kept for it, and a test finds a
node by its declared role, capability or place, never by a written name.

A bound Location may carry `external_peer = { name = "...", parties = ["..."] }`
for Topology. The environment's firewall selects the machine; its
`[environment.far_ends.parties]` table supplies the associated Party names.
This observation metadata is preserved in a node's slice and grants no rights
(ADR-0052, amendment 2026-12-15).

`binding::bound_nodes` includes nodes bound only to Work Processes as well
as those with Receive Locations or Send Ports, deduplicated. Storage traffic
attribution therefore includes processing-only nodes without inventing traffic.

Central Party administration writes an identity once with its direction and
mechanism. Incoming identities may reference central verification material;
outgoing and bidirectional identities require a named secret. Both covers
receive and send without granting process or operator rights. Artifacts refer
to the Party instead of repeating credential setup (ADR-0019, amendment 2026-12-15).
