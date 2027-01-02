# The node configuration document

A node's document is written once for the whole cluster, in its
`cluster.xmip`, and sliced to each node as it is deployed: every section below
is written there at the top for every node, or under `[nodes.<name>]` for
one ([`cluster-configuration.md`](cluster-configuration.md); ADR-0031,
amendment 2026-10-03). A slice ends in the `[signature]` table its
cluster's authority signs it under, which no node reads as configuration:
a node runs the text above it only where the signature verifies (ADR-0031,
amendment 2026-11-06). A slice that verifies and that the node cannot
start — a technology its build lacks, a listener that will not bind — is
refused as it starts, and the node runs its active configuration, the last
slice that ran, kept beside its pin in its data directory, and tries the
slice again at its next start (ADR-0031, amendment 2026-11-12):
`<node>/configuration` says which slice runs and why the other did not.

A Work Process passes through four things, kept apart here because each is
a different act:

1. **Declaration** — `[[work_processes]]` in this document, or a Xmip
   Application's Work Process bound by it: its name, whether it starts, the
   Modules and Extensions it needs and the compiled unit that is its flow.
   No repository is created.
2. **Compilation** — what a developer designs in VS Code is compiled at
   design time into a native Module the node loads; the node never
   interprets a design (ADR-0066).
3. **Materialization** — the Xmip Service validates every declaration as the
   node starts and plans it into the execution tree, refusing what names a
   Module or Extension it cannot have, and its Xmip Host Services start it.
4. **Execution** — a Xmip Journey to it is created when a Subscription matches a
   Message, which is routing, and its Stages run, wait and resume with their state in the Ledger (`runtime-model.md`
   section 22).

Declaration and the validation and planning of materialization are
[built, in the assembled service](../../../../doc/architecture/estate-map.md#process-declaration): a node
publishes each Work Process as planned, not started. Compilation at design
time and execution are [built, in the assembled service](../../../../doc/architecture/estate-map.md#process-execution)
(ADR-0066, amendments 2026-10-22 and 2026-11-24): a Work Process naming its unit by `module`
and `unit` is opened from that module's library as the node starts, and the
node's Work Process step takes a turn of its Instance for each Message bound
for it.

## What a node's flow is made of

From `module/platform/configure/src/`:

- **`WorkProcessConfiguration`** — `name`, `start`, `required_modules`,
  `extensions`, and `module`, `unit` and `settings`, the compiled Work Process
  unit that is its flow (*Compiled units* below; ADR-0066, amendment
  2026-10-22). The lists default to empty when
  omitted, as the document's own lists do (ADR-0031, amendment 2026-09-24);
  `name` and `start` have no default. How many of its Messages go at once is
  the Correlation its Application names it by (`runtime-model.md`
  section 3, *Sequences*).
- **`Correlation`** — `[[correlations]]`: `name`, `keys` and `on_failure`,
  declared once for the cluster (`correlation.rs`).
- **`ConfiguredLocation`** — a Receive or a Send Location: a `name`, the
  `address` it is entered by, and whether it will `start`. `name` and
  `address` have no default; a document that leaves out `address` is
  refused, not completed. **The address alone says how**: the scheme it is
  entered with chooses the transport that moves it, as each transport
  declares its schemes — a path or `file://` is a file's, `ftp://` and
  `ftps://` FTP's, `sftp://` SFTP's, `http://` and `https://` HTTP's — and
  the rest of it says where and as whom: `sftp://party-x@host/in` logs in
  as `party-x`, `ftps://` and `https://` ask for TLS (ADR-0064, amendment
  2026-10-28; `ConfiguredLocation::scheme`). A scheme no transport the node
  carries declares is refused as it starts, naming the schemes it carries.
  A Location starts unless its `start` says `false`, when the node knows
  it, opens nothing for it, and every surface shows it as "not started:
  the configuration says false" (`configure::NOT_STARTED`). A bound
  Send Port is held to the same rule. `secret`, optional, names the
  secret a Location presents to the party it connects to — a password, an
  SSH key or a certificate with its key — by name, never the secret: the
  value is kept in the Xmip Administration Database, set with
  `Set-XmipSecret`, and read as the Location connects (ADR-0019, amendment
  2026-10-29). A Receive Location runs the identity pipeline (identify →
  authenticate → authorize, ADR-0019); a Send Location presents identity
  (ADR-0033): its own `secret`, or the Party its `party` names, never both,
  and naming neither, its Send Port's `party`, then its Send Port Group's,
  then Xmip's own certificate (`presenting.rs`; ADR-0019 clause 3,
  amendment 2026-12-03). `settings`, `contract` and `contract_settings`, optional, are
  what the Location gives its technologies: *A Location's settings* below.
  `encoding`, optional, names the encoding its text is in on the wire, such
  as `ISO-8859-1`: a Receive Location that gives none reads it from the text
  or its transport, and a Send Location that gives none takes its Send Port's,
  then its Send Port Group's, then the one the Message arrived in (ADR-0038,
  amendment 2026-12-29).
  `accept`, a Receive Location's alone, is the closed set it authenticates:
  *What a Receive Location accepts* below.
- **`ApplicationBinding`** — `[[applications]]`, a Xmip Application the node
  runs and the environment's side of it; *Binding a Xmip Application* below.

A node's flow is **Receive Location → Work Process → Send Location**, each Location's transport chosen by its address and its contract *module* named.

## Two ways to author it

1. **The designer** — the VS Code extension, a view over the cluster's file
   that edits it in place
   ([`cluster-configuration.md`](cluster-configuration.md), *The designer's
   views of it*). Operations opens the file read-only (ADR-0064, amendment
   2026-12-16).
2. **The configuration TOML directly** — the same document the designer
   reads and writes. Minimal shape, a node that takes files from one folder
   and puts them in another:
   ```toml
   # a complete node file
   roles = "receiving, work-processing, sending, storage"  # one machine keeps Xmip Storage itself

   [service]
   name = "xmip-<node>"
   cluster_name = "<cluster>"
   node_name = "<node>"

   [[modules]]                          # the compiled Work Process, built from its design
   name = "invoices"
   start = true
   [modules.manifest]
   capabilities = []
   offline = true
   [modules.manifest.identity]
   name = "invoices"
   version = "1.0.0"
   [modules.manifest.entrypoint]
   library_path = "invoices.dll"
   [[modules.manifest.units]]
   name = "Invoices"
   capability = "work-process"
   stages = ["process"]
   offline = true

   [[work_processes]]
   name = "invoices"
   start = true
   module = "invoices"                  # the [[modules]] entry holding its unit
   unit = "Invoices"                    # the unit, as its manifest names it

   [[receive_locations]]
   name = "drop"
   address = "/var/xmip/in/invoices"   # a path: the file transport's
   [receive_locations.accept]
   mechanism = ["circumstance"]        # a drop folder's implied identity
   transport = "claimed"               # which nothing proves: taken where written

   [[send_locations]]
   name = "forward"
   address = "/var/xmip/out/invoices"  # a directory: each file under its received name
   ```
   `# a complete node file` marks it as a whole document:
   `test/Example.Test.ps1` at the estate root has the runtime validate every
   block so marked, in this document and every other.

## The key store a node's records are sealed under

A node declaring the `storage` role that lists no Storage node in
`[storage]` is its own embedded Storage node; only a node with the Storage
role stores, and one declaring neither the role nor `[storage] nodes` is
refused as it starts, in words naming both (ADR-0056, amendment
2026-10-20). Its roles are the top-level `roles`, the role words its
cluster's `[nodes.<name>] roles` declares, which the slice writes there
(`src/lib.rs`, [`cluster-configuration.md`](cluster-configuration.md)),
and its Node capabilities the top-level `capabilities`, which the slice
writes there too: words naming what its environment gives it, which only
placement reads (ADR-0056, amendment 2026-11-24).
An embedded Storage node's databases Xmip encrypts itself: every record sealed
under a data key a key store wraps (ADR-0063). What a node keeps across a
restart — a paused Subscription's standing in the administration database,
the Messages it holds in the Ledger (ADR-0013, amendments 2026-09-30 and
2026-10-03) — is kept there. The engines are no node's choice: the runtime
database is always RocksDB (ADR-0015 and ADR-0018, amendments 2026-10-01),
and `engine` and `place` are refused as unknown keys. `[store]` names the
key store, and every key may be left out (`src/store.rs`, ADR-0018
amendments 2026-09-30 and 2026-10-03):

```toml
# a complete node file
roles = "storage"                             # it keeps Xmip Storage itself

[service]
name = "xmip-<node>"
cluster_name = "<cluster>"
node_name = "<node>"
data = "../data"                              # the default

[store]
key_store = "xmip-core-secret-dpapi"          # the platform's, by default
keys = "../data/key"                          # the default
```

- **`[service] cluster_name`** is the cluster's name, and a node's slice
  always carries it. A cluster's file may declare it; where it declares
  none, its `[service] short_name` names the cluster: one rule,
  `cluster::cluster_name`, which every reader asks
  ([`cluster-configuration.md`](cluster-configuration.md), *The slice*).
- **`[service] short_name`** is the cluster's short name, which every
  operator surface shows for the cluster, its tooltip carrying the rest: the
  cluster's file declares it and the slice gives it to every node, one to
  twelve letters, digits or hyphens, the first a letter (`ShortName`,
  `service::short_name`; ADR-0028, amendment 2026-11-28). Absent, a surface
  shows the cluster's name. `[service]` refuses a key it does not read.
- **`[service] nodes`** lists every node of the cluster, and the slice
  alone writes it, from the cluster's `[nodes]`. The cluster's authority
  issues a node's certificate only where its subject is one of them, and
  Xmip Storage admits as a node only a certificate whose common name is one
  (`ServiceConfiguration::cluster_nodes`; ADR-0034, amendment 2026-12-06).
  A file that lists none is a cluster of its one node.
- **`[service] data`** is the node's data directory, relative to this file;
  absent, `../data`, which in the installed layout is the `data` beside the
  `config` this file is in (ADR-0015 clause 10). The embedded Storage node
  (`<data>/storage`), its keys and the orders an operator leaves for the
  node (`<data>/orders`) are there unless `[store]` says otherwise.
- **`key_store`**: the platform's key store by default —
  `xmip-core-secret-dpapi` on Windows, `xmip-core-secret-file` on every
  Unix, macOS among them. `xmip-core-secret-keychain` is a macOS node's
  where it is named here: the keychain opens only inside its owner's login
  session, which a node started as a launchd daemon or over ssh has not
  (ADR-0063, amendment 2026-12-06).
- **`keys`**: where a key store that keeps files keeps them; absent,
  `<data>/key`. The keychain keeps its keys as items and does not read it.

Which key stores a node can use is its program's: `xmip-service` links them
by build feature, as it links transports, and RocksDB and SQLite with them.
A node naming a key store its program was not built with is refused as it
starts, and so is a Storage node whose databases do not open — another
process holding them among the reasons, and a program built without RocksDB
or SQLite.

## Where it is operated from: `[operate]`

`[operate]` is the node's operate listener (ADR-0067; ADR-0014, amendments
2026-10-12 and 2026-10-13): where a surface reads the node's publication,
follows it and acts on it, over gRPC. `local` is its endpoint on this
machine — `xmip --local`, `-Local`, a GUI whose `Surface` is `local` — a
named pipe on Windows and a Unix domain socket elsewhere, opened only by the
node's account, the machine's administrators (the superuser on Unix) and each
account or group `admit` names, every caller the account the operating system
says its process runs as — decided by the owner, 2026-10-19: *local callers
are proven by the operating system*; a tcp connection over loopback is
trusted for nothing and presents a certificate like any other (problem
35). A name in `admit` the system does not know is refused as the node
starts. On Unix, where `admit` names anyone, the socket is `0660` and
belongs to `group`, the node's own group where it is left out: the file
system lets only that group's members connect, and the node judges each
against `admit` after (the owner, 2026-10-21); a group the system does not
know, or one the node's account is no member of, is refused as the node
starts. **It always starts** — decided by
the owner, 2026-10-13: *the local endpoint always starts, named `xmip-<node>`
unless the configuration names it* — at `\\.\pipe\<name>` on Windows and
elsewhere in its node's folder, named as the endpoint is,
`/run/xmip/<name>/<name>.sock` on Linux and `/var/run/xmip/<name>/<name>.sock`
on macOS: the folder the systemd unit or a launchd daemon makes for the
node's account in the root-owned one (ADR-0014, amendment 2026-11-15), or,
for a node no service manager started, in the folder
`XMIP_RUNTIME_DIRECTORY` names, where the node makes its own. A name may
change, the folder may not; a name that would leave it, or a socket's path
longer than the system holds (107 bytes on Linux, 103 on macOS), is
refused. `listen` is its address for another machine — `xmip
--remote`, `-Remote`, a GUI whose `Surface` is `remote` — inside Xmip's
mutual TLS, and takes `certificate`, `key` and `anchors` with it; without
it the node serves no network listener. With no `[operate]` at all the node
serves `xmip-<node>` and grants no caller a role, so every call is refused:

```toml
[operate]
local = "xmip-node1"                # the local endpoint's name; xmip-<node> if left out
listen = "0.0.0.0:7401"             # host:port; no port is assumed
certificate = "tls/node.pem"        # this node's PEM chain, leaf first
key = "tls/node.key"                # its PEM private key
anchors = "tls/cluster-anchor.pem"  # what a surface's certificate must reach
observers = ["CN=watch@example.org"]                 # who watches
operators = ['CONTOSO\jane', "CN=jane@example.org"]  # who also acts and configures
developers = ["build.example.org"]                   # who also builds
admit = ['CONTOSO\xmip-operators']  # who else may open the local endpoint
group = "xmip-operators"            # on Unix, the socket's group; the node's own if left out
relay = ['CONTOSO\xmip-web']        # who may act for a caller it vouches for
```

A relative path is relative to the configuration file. Every caller on the
network is the certificate it presented, and on the local endpoint the user
its process runs as. **Which role each holds is its own** (ADR-0009,
amendment 2026-11-07): `observers`, `operators` and `developers` each list
the callers holding that role — a certificate by its subject or by an
alternative name it carries, a DNS name or a user principal name; an
account by the name the operating system gives it, `DOMAIN\user` on
Windows, without regard to case there. A caller no list names holds no role
and is refused every call, reading the publication included: a certificate
reaching `anchors` proves who it is and grants nothing. A name listed under
two roles is refused as the node starts, as is a key it does not know.
A node sliced from a cluster's file lists among its `observers`, beside
whom the file names, every node the file declares with the monitoring
role, `CN=<node>` by its node certificate, which reads the node's
publication to gather the cluster's view (ADR-0009, amendment 2026-11-13);
a name the file already lists under a role keeps it.

What bounds each listener against a caller that holds it up rather than
asks it anything is `[tuning]`'s, per cluster and per node:
`operate_connections` (256), the connections it answers at once,
`operate_handshakes` (32), how many of them may be in their handshake, and
`operate_handshake` (`"10s"`), how long a handshake may take in all, however
slowly it is sent. A connection past either count is closed as it is
accepted, and the audit told once for each run of them.

`relay` names who may act for a caller it serves (ADR-0009, amendments
2026-11-01 and 2026-11-02): a web host takes its browsers' TLS, and the node,
not the host, decides who acts. Each identity it names — an account on the
local endpoint, a certificate's subject on the network listener — may ask the
node for fresh nonces and hand it a browser's handshake bound to one; the node
checks that the browser signed it with its certificate's key, to that
relay's own listener under `anchors`, verifies the browser's chain against
`anchors` and its own authentication gate before it holds the caller, acts for that
caller by the role the lists grant the caller's own certificate, never the
relay's — a relay that follows the node is listed itself, as an Observer at
least — and audits who and the
relay it came through. A handle a relay was answered is no one through any
other identity, and ends with the caller's certificate or when the relay
lets it go. Relaying grants no act of its own. `relay` takes `anchors`,
also where there is no `listen`; nobody relays where it is left out, and a
host acting for a browser is then refused in words. `xmip-service` refuses to start a node whose listener cannot
bind or whose files cannot be read, as it refuses any node that cannot
start.

## Where a node's certificates come from: `[provision]`

A node's certificates are obtained and renewed by `xmip-core-provision`
(ADR-0034; ADR-0033, amendment 2026-10-13), one table per purpose
(`XmipConfigurationDocument::provision`, each as written):
`[provision.receive]` for what a Party reaches — a Receive Location's server
certificate — and `[provision.node]` for node to node, where each end presents
one in mutual TLS and so needs server and client authentication. `source`
names the technology by its module name and the rest of the table is its
settings; a table with no `source` is the operator's own files. A certificate
is obtained again at two thirds of the life it was issued with, whatever that
life is. No source is a default; Let's Encrypt is one directory an `acme`
source may name, and serves `receive` only: it has issued no client
authentication since 2026-07-08, so between nodes the cluster's own
authority issues.

```toml
[provision.receive]                      # what Parties reach
source = "xmip-core-provision-acme"
directory = "https://acme-v02.api.letsencrypt.org/directory"
names = "gateway.example"                # DNS names, comma-separated
agree_terms = true                       # the authority's terms; false unless said
challenge = "http-01"                    # or "dns-01"
challenge_listen = "0.0.0.0:8080"        # any port; public port 80 forwarded here

[provision.node]                         # between nodes
source = "xmip-core-provision-acme"
directory = "https://<authority-node>.example:9443/directory"
anchors = "tls/cluster-anchor.pem"       # the cluster authority's certificate
names = "<node>.example"
challenge_listen = "0.0.0.0:80"
```

| `source` | settings |
| --- | --- |
| none: the operator's files | `certificate` and `key` required, PEM, relative to this file; `anchors` optional |
| `xmip-core-provision-acme` | `directory` and `names` required; `challenge` `http-01` (default) or `dns-01`; `challenge_listen` (default `0.0.0.0:80`); `anchors`, the PEM the directory's TLS certificate must reach (absent, the operating system's trust store); `contact`; `agree_terms` (default false); `timeout` (default `10s`); `validation_wait` (default `2m`) |
| `xmip-core-provision-internal-ca` | `names`, `lifetime` and `authority_lifetime` required; `authority`, the folder it is kept in (default `authority`, beside this file); `serve`, host and port where it answers ACME for the premises; `publish`, host and port where it publishes its revocation list and certificate over plain HTTP; `published_at`, the `http://host:port` the premises reach that at, which every certificate it signs names; `challenge_port`, where it asks a node's http-01 answer (default 80); `dns_server`, host and port of the DNS server on the premises it checks dns-01 against |
| `xmip-core-provision-self-signed` | `names` and `lifetime` required: a lone offline node, its certificate its own anchor |

- **http-01** is asked on the name's port 80 by Let's Encrypt and on no
  other port; the node's answer listens wherever `challenge_listen` says,
  and one that listens elsewhere is reached from public port 80 through
  forwarding. A port below 1024 needs an account allowed to bind it.
- **dns-01** needs no port and suits a node behind a firewall; it writes the
  domain's TXT record through a DNS provider's module (`acme::DnsWriter`).
  Xmip ships none for a vendor, and a node choosing dns-01 with none linked
  is refused in words.
- **The cluster's authority** keeps its root in the purpose's place and
  issues to its own node directly; with `serve`, every other node names its
  directory, `https://<its first name>:<port>/directory`, and its certificate
  as `anchors`, and obtains its own by ACME like any other.
- **The premises' own ACME service** (ADR-0034, amendment 2026-10-22): with
  `serve`, `xmip-service` answers ACME there for every client on the
  premises — Xmip's nodes and any third party's, lego proved — with ACME
  Renewal Information (RFC 9773) and revocation, until the node drains, and
  with `publish` its revocation list (`/crl`) and certificate
  (`/authority.cer`) over plain HTTP; `xmip-service --listening` says both
  ports. Every surface sets it up, inspects, revokes from, exports and
  backs up the folder `authority` names (`xmip certificate`,
  `Get-XmipCertificate`).
- **A node's certificate always comes from the cluster's authority**: a
  `[provision.node]` whose source trusts the operating system's store — a
  public authority — is refused, so `anchors` names the cluster
  authority's anchor. Let's Encrypt serves `[provision.receive]`, the
  public server side, alone (the owner, 2026-10-22).

**A person's certificate** — purpose `operator`, client authentication
alone, its subject the person — is never obtained by a node: the person's
surface makes its own key and a request, and the node whose authority
signs it says where that authority is kept and how long the certificate
lasts (ADR-0034, amendment 2026-10-15). The table names no `source`:

```toml
[provision.operator]                     # on the node whose authority signs
authority = "authority"                  # holds authority.key and authority.pem; relative to this file
lifetime = "720h"                        # thirty days unless said
```

`xmip certificate <request> --sign <this file>` and
`New-XmipCertificate -Request <request> -Configuration <this file>` sign by
it; a request asking more than client authentication for a person is
refused. The table comes in the node's signed slice, declared for the node
in the cluster's file as `[nodes.<name>.provision.operator]`, and the file
is read as its trust admits a slice: one edited by hand is refused
(ADR-0031, amendment 2026-11-19).

A table is read through its technology's declaration
(`provision::read`): an unknown purpose, a `source` the program does not
link — naming those it does — an unknown key, a value of the wrong kind and
a required setting left out are each refused, naming the setting. Which
sources a node can use is its program's. `xmip-service` reads
`[provision.receive]` as it starts, from the operator's own files alone, and
hands it to every transport as the TLS its receives terminate with; it
starts no provisioner, so a table naming a `source` is refused. It reads
`[provision.node]` only to serve the cluster's authority where it names
`internal-ca` and `serve`: certificates still reach a node as files under
`[operate]` and the Storage tables (open problem 27), carried across an air
gap where no route reaches the authority (`xmip certificate --node`,
`--import`).

## What a node runs by: `[tuning]`

Every outward and hardware assumption a node runs by is configured, per
cluster and per node, under `[tuning]` in `cluster.xmip` and
`[nodes.<name>.tuning]` for one node, the node's winning in its slice
([`cluster-configuration.md`](cluster-configuration.md); ADR-0031,
amendment 2026-10-03). Every key may be left out; its default is the
built-in value:

```toml
[tuning]
favor = "speed"                             # or "resources": moves the defaults of the keys that say so
tcp_segment = 1460                          # bytes, 536 to 9000
segments = 44                               # TCP segments a chunk holds, 1 to 1024
receive_threads_per_hardware_thread = 2     # 1 to 64
receive_idle = "1m"                         # a receive thread's idle time
receive_poll = "1s"                         # a polled Location's rest after finding nothing
receive_sweep = "1s"                        # a watched Location's recovery sweep
receive_backoff = "5s"                      # a Receive Location's rest after a failure
receive_drain = "1s"                        # the longest a stopping Location drains
receive_handshake = "5s"                    # a TLS handshake in all, apart from a Location's wait
receive_turn = "1m"                         # the most one caller's turn on a Receive Location takes
node_receive_threads_per_hardware_thread = 4 # 1 to 256
receive_chunks_per_thread = 8               # 1 to 4096
send_threads_per_hardware_thread = 2        # 1 to 64
send_idle = "1m"                            # a send thread's idle time
send_lease = "30s"                          # how long a claim on a Message holds
send_scan = "1s"                            # how often the send queues are read
work_threads_per_hardware_thread = 2        # 1 to 64
work_scan = "1s"                            # how often the Work Processes' queues are read
failed_window = 100                         # oldest failed Messages kept per Send Port, 1 to 10000
send_chunks_per_thread = 16                 # 1 to 65536
# whole_chunks = 768                        # one Message held whole, 1 to 1048576; left out, the byte budget
large_threads = 4                           # large Messages carried and sent at once, 1 to 4096
large_chunks_per_thread = 16                # 1 to 65536
stream_stall = "100ms"                      # how long a send taking nothing holds its Stream's others back
pressure_window = "1m"                      # how long pressure lasts before a resource is Stressed
exhausted_share = 90                        # percent of its most held when Exhausted, 1 to 100
storage_timeout = "5s"                      # each connect and read to a Storage node
storage_pass_over = "5s"                    # how long one that did not answer waits its turn
storage_beat = "100ms"                      # how often a primary says it is there to a standby
storage_silence = "1s"                      # how long a Storage node waits to hear from another
storage_kept = 67108864                     # bytes of writes kept for a standby, 1048576 to 68719476736
storage_wait = "1m"                         # the longest a Storage node holds one node's wait
storage_unwaited = 16384                    # of what no node waits on, how many a Storage node keeps
storage_writer_kept = 16777216              # the bytes of what it wrote a Storage node's writer keeps
storage_connections = 1024                  # connections the node's own Storage node answers at once
storage_handshakes = 64                     # of them in their handshake at once
storage_handshake = "5s"                    # how long a handshake with it may take in all
local_timeout = "2s"                        # how long a call to the local endpoint waits
operate_connections = 256                   # connections each operate listener answers at once
operate_handshakes = 32                     # of them in their handshake at once
operate_handshake = "10s"                   # how long a handshake may take in all
operate_act = "1s"                          # how long a door holds an act's asker
sync_beat = "1s"                            # how often an idle sync link says it is alive
sync_silence = "3s"                         # how long a sync link may say nothing
sync_handshake = "5s"                       # how long a sync link's handshake may take
sync_connect = "2s"                         # the most a connect to a member waits
sync_write = "10s"                          # the most a write waits on a node not reading
sync_retry = "50ms"                         # the first wait before a member is tried again
sync_retry_most = "1s"                      # the longest wait before it is tried again
sync_follow = "1m"                          # how often the members are read again
sync_connections = 256                      # connections the sync listener answers at once
sync_handshakes = 32                        # of them in their handshake at once
connect_retransmit = "1s"                   # a connect's wait for an answer before its SYN goes again
connect_retransmissions = 1                 # how often an unanswered SYN goes again, 0 to 8
```

- **`favor`**: what the node favors where a key trades speed for
  resources. `speed`, the default, keeps every key at its default;
  `resources` moves the defaults of the keys whose meaning says so, today
  `receive_threads_per_hardware_thread` to 1, some 25% less memory at the
  peak through a burst of small files for some 3% of its speed. It moves
  no key that changes what the node takes, and a key set by hand wins over
  either. Each key's cost and gain, measured, is in `deployment-model.md`
  section 8 (ADR-0031, amendment 2026-12-06).
- **`tcp_segment`** and **`segments`**: a Stream is written to the Ledger
  in chunks of `segments` × `tcp_segment` bytes, 64,240 by default
  (`runtime-model.md` section 3).
- **`receive_threads_per_hardware_thread`** and **`receive_idle`**: a
  Receive Location's pool grows to this many threads per hardware thread
  the machine runs, and a thread with nothing to do ends after its idle
  time.
- **`receive_poll`** and **`receive_backoff`**: how long a Receive
  Location rests before it asks its transport again: `receive_poll` after a
  receive that found nothing, where the transport is polled — its receive
  looks and returns at once, a directory listed, a query run
  (`transport::Waiting`); `receive_backoff` after any receive that failed in
  a way asking again may mend, a broker refusing connections among them.
  Each is measured from when that receive began; a stop ends the rest at
  once. A Location whose receive waited for what arrives and found nothing
  is asked again at once (`runtime-model.md` section 5, *How a receive
  runs*).
- **`receive_sweep`**: how long a polled Receive Location whose far end
  tells it of a change — a file Receive Location's drop directory, watched
  by the operating system's change notification (`transport::Notice`) —
  rests after a receive that found nothing when no word comes: its
  recovery sweep, for a file that lay there before the watch began or a
  word missed. The word ends the rest at once (ADR-0024, amendment
  2026-10-20).
- **`receive_drain`**: how long, from the node's stop, a Receive Location
  whose receive waits and whose far end let go of what it handed over —
  raw TCP, a datagram — goes on taking what is already queued for it; it
  stops sooner at the first receive that finds nothing (`runtime-model.md`
  section 5, *A stop drains what the far end already let go of*).
- **`receive_handshake`**: the most a TLS handshake a Receive Location
  terminates takes in all (`tls = true`, or an address that asks for TLS),
  however its bytes come. It is the
  guard's, apart from the Location's own `timeout`, which bounds the
  content and is put back before a byte of it is read, so a Location's
  wait is never raised for a slow handshake (ADR-0033, amendment
  2026-10-20).
- **`receive_turn`**: the most one caller's turn on a Receive Location
  takes — one request, frame or message read whole — every read of it
  waiting only what is left. A Location takes its callers' turns one after
  another, so a caller that sends part of an exchange and stops, or a byte
  inside each read's wait, is turned away at the deadline and the others
  are served; the Location's own `timeout` still bounds each read. A
  minute by default, enough for 64 MiB at ten megabits a second: a slower
  network carrying large Streams wants more, and an open network facing
  callers it does not know may want less (`runtime-model.md` section 5;
  ADR-0018, amendment 2026-11-14).
- **`node_receive_threads_per_hardware_thread`** and
  **`receive_chunks_per_thread`**: the node's budget beside each Receive
  Location's own pool. The node carries at most this many arrivals per
  hardware thread at once across all its Receive Locations, and its carries
  hold at most `receive_chunks_per_thread` chunks of Streams each, on
  average; a carry is counted as holding eight — the chunk it writes, the
  one it reads ahead, and what Xmip Storage encodes and seals of it,
  measured at seven at most — so by default the carries bound the bytes. A receive takes no more arrivals than its Location's pool and the
  node have room for, and what it does not take stays at its far end
  (`runtime-model.md` section 3, *A node's budget beside its pools*).
- **`send_threads_per_hardware_thread`** and **`send_idle`**: the same for
  the node's one Send pool (`runtime-model.md` section 3).
- **`send_chunks_per_thread`**: the bytes the node's sends hold at once,
  in chunks for each thread of the Send pool, beside the pool's count of
  Messages. A send whose transport streams is counted as holding six
  chunks, what reading it holds, measured at a little over five; one
  whose transport gathers the whole Message holds all of it, and waits for
  room where others hold the rest (`runtime-model.md` section 10).
- **`whole_chunks`**: the node's ceiling, in chunks, as the budgets above
  are counted: the most of one Message a step that must hold it whole
  takes — a bound schema, a path language over the whole document, a
  transport that gathers its body — and the size above which a Message is
  large. Left out, the smaller of the node's two byte budgets, its
  carries' and its sends', so one Message held whole fits either: 768
  chunks, about 49 MB, on a machine of 24 hardware threads by default, and
  less where the budgets are set lower. A Receive Location that takes no
  large Messages reads no more of one than its ceiling and a byte, and
  refuses it in words before its sender is told, audited as a refusal; no
  large Message matches a Send Port that takes none, and one nothing takes
  is a Dead Message saying why. A Location and Port that take large
  Messages (`allow_large_message`, in the Application) lift the ceiling:
  they stream a Message whatever its size, and a step there that would
  still hold one whole refuses it in words, as the ceiling's own
  (`runtime-model.md` section 3, *Nothing above the ceiling is held
  whole*; ADR-0018, amendments 2026-12-02 and 2026-12-03).
- **`large_threads`** and **`large_chunks_per_thread`**: the node's large
  lane, beside its Receive Locations' pools and its Send pool. Every
  Message of a Location or Port that takes large Messages, small ones too,
  is carried and sent in it: at most `large_threads` at once each way, 4
  by default whatever the machine, holding at most
  `large_chunks_per_thread` chunks each on average, 16 by default, or the
  few chunks one Message holds where that is more. A large Message
  streams, so it holds no more than any other; the lane keeps it from
  waiting ahead of the small ones, and them ahead of it (ADR-0018,
  amendment 2026-12-03; ADR-0031, amendment 2026-12-03). The defaults are
  drafts for the owner.
- **`stream_stall`**: how long a send of a fan-out that takes no chunk of
  its Stream holds the sends of the same Stream ahead of it back before
  they leave it behind, to read what it missed from Xmip Storage once it
  takes again. While it keeps taking it is waited for, however slowly
  (ADR-0018, amendment 2026-10-27). The 100 ms is a draft for the owner.
- **`pressure_window`** and **`exhausted_share`**: how the node says load.
  Each resource it bounds — a pool's threads, the Send pool's places, the
  Work pool's turns, a lane's carries and byte budgets — is Working while
  work waits for room in it and it keeps up, Stressed where that work
  never cleared across `pressure_window`, ends no smaller than it began
  and the oldest of it waited the whole window, and Exhausted where it is
  Stressed holding `exhausted_share` percent of its most or more; never
  from a queue's depth alone. A minute and ninety by default: a burst a
  queue absorbs clears within a minute, and with under a tenth left a
  resource cannot take in the burst that strained it (ADR-0076, clause 2;
  ADR-0031, amendment 2026-12-03, pressure).
- **`send_lease`** and **`send_scan`**: how long a claim on a Message holds
  before it lapses unless renewed, and how often the queues of the Send
  Ports this node sends are read for unclaimed Messages (`runtime-model.md`
  section 10). A queue another node puts a Message in is read at once, the
  node waiting on its queues in Xmip Storage, so the scan is the bound on
  one wait and recovery's, finding a claim that lapsed on a node that died.
- **`work_threads_per_hardware_thread`**: the most threads the node's
  Work pool runs per hardware thread, its idle time `send_idle`'s. It is
  also the most turns the Work Process step holds at once, queued or
  running, shared among the Work Processes with work; what has no place
  stays in the Ledger, read a page at a time (`runtime-model.md` section 3;
  ADR-0066, third amendment 2026-11-12).
- **`work_scan`**: the same for the queues of the Work Processes the node
  runs, and their timers' recovery (ADR-0066, amendment 2026-11-12).
- **`failed_window`**: how many of the oldest failed Messages of each Send
  Port the node keeps and publishes. Xmip Storage keeps the count and every
  one of them in the Ledger, in each queue's index of failed Messages; a
  surface pages the rest from there, so the node's memory stays bounded
  however many fail (`runtime-model.md` section 10).
- **`storage_timeout`** and **`storage_pass_over`**: what bounds each
  connect to and read from a Storage node, and how long one that did not
  answer — or said it is a standby — is asked only after the rest
  ([built, in the assembled service](../../../../doc/architecture/estate-map.md#storage-nodes)).
- **`storage_beat`**, **`storage_silence`** and **`storage_kept`**: on a
  Storage node one of several, how often a primary says it is there to an
  idle standby, and its successor that it is keeping its epoch still as
  the primary stops in order (100 ms), how long it waits to hear from
  another — a standing asked, its primary's next write or beat, its
  successor's word as it hands over, waited for as long as it comes
  (ADR-0056, amendment 2026-12-05) — and how often a
  primary asks the others what they are (1 s), which is also the least
  time between two rounds of asking them again for a node's certificate
  none of them presented, as one asks to follow (ADR-0056, amendment
  2026-12-02), and how many bytes of each
  database's writes a primary
  keeps for a standby behind it (64 MiB); one further behind is copied whole
  ([built, in the assembled service](../../../../doc/architecture/estate-map.md#storage-standby)).
- **`storage_wait`**: on a Storage node, the longest it holds one node's
  wait on its queues before it answers that nothing moved (a minute), so a
  node that vanished mid-wait holds none of its threads longer; the node
  waiting asks again, and one whose `send_scan` or `work_scan` is longer
  rests the rest of it, its scan reading the queues meanwhile (ADR-0018,
  amendment 2026-11-12).
- **`storage_unwaited`**: on a Storage node — the only one, or the primary
  among several — how many of what no node waits on now (a queue's tail or
  head, an Instance, a key) it keeps where its writer left it, so a wait on
  one again reads nothing (16,384, about 3 MB at most; 0 to 4,194,304).
  Past that, the longest unwaited is let go and read from the store when
  next waited on, so what it keeps follows the waits under way, never every
  conversation it ever carried; what a node waits on now is always kept
  (ADR-0018, amendment 2026-11-12).
- **`storage_writer_kept`**: on a Storage node — the only one, or the
  primary among several — how many bytes of the records it wrote its one
  writer keeps as it left them: each claim, Journey, queue's entry, index
  and places, places by when each is due, holder's count, failed Message's
  and Dead Message Queue's records and Work Process Instance a later write
  decides on, so that write reads none of them from the store — a
  Message's hand-on none of what its Publication wrote (16,777,216, sixteen
  mebibytes, some eight thousand Messages between their Publication and
  their hand-on; 0 to 68,719,476,736; 0 keeps none, each read every
  write). Past that, the first kept is let go and read again by the next
  write that asks (ADR-0018, amendment 2026-11-15).
- **`storage_connections`**, **`storage_handshakes`** and
  **`storage_handshake`**: on a node that serves its own Storage node at
  `[storage] listen`, what bounds that listener against a peer that holds
  it up rather than asks it anything, as the operate keys below bound an
  operate listener: a connection past either count is closed as it is
  accepted, and a handshake not done within `storage_handshake` in all —
  however it is read, a byte at a time included — is cut before a request
  is read. While it closes connections past a count, the node's
  `<node>/storage` says so. 1,024 connections, since a node holds one for
  each of its threads asking at once — its receive, send and work pools —
  and so does every node of the cluster; 64 in their handshake, since a
  node opens its connections one at a time as its threads need them; and
  five seconds, a node's own wait on a Storage node (`storage_timeout`;
  ADR-0031, amendment 2026-12-02).
- **`local_timeout`**: how long a surface's call to the node's local
  endpoint waits — decided by the owner, 2026-10-13: *a local call waits at
  most a set time — `[tuning]`, default 2 s — then says the node did not
  answer and shows it so; the tool recovers on its own.* The node declares
  it beside its endpoint (`local_timeout_ms`, ADR-0053), and a surface on
  the machine that names no wait of its own takes it from there.
- **`operate_connections`**, **`operate_handshakes`** and
  **`operate_handshake`**: what bounds each operate listener against a
  caller that holds it up rather than asks it anything (`[operate]` above,
  `plane::limits`): a connection past either count is closed as it is
  accepted, and a handshake not done within `operate_handshake` in all —
  however it is read, a byte at a time included — is cut. The handshake's
  default is the web host's secure listener's own bound
  (`secure_listener::HANDSHAKE_WITHIN`). The counts and the bounded
  handshake are the estate's one, every listener of Xmip's own parts
  bounded by them (`net::accepting`, `tls::bounded`; ADR-0031, amendment
  2026-12-02).
- **`operate_act`**: how long this node, as the door an operator's act is
  asked at, holds the asker's call while the node it is asked of takes it
  through Xmip Storage (ADR-0014, amendment 2026-11-13); past it the asker
  is told the act is *asked*, and its node takes it as soon as it runs.
- **`sync_beat`** to **`sync_handshakes`**: the bounds the sync plane runs
  by (`xmip-core-cluster`'s `sync`; ADR-0065 and ADR-0067, amendments
  2026-11-13): how often an idle link beats and how long silence is taken
  for a broken link, the bounds on a link's handshake, connect and write,
  how often a waiting read looks whether its side ends, the waits before a
  member that could not be reached is tried again — doubled each time from
  `sync_retry` up to `sync_retry_most` — and how often the members are
  read again when nothing says they changed. The sync listener is bounded
  as an operate listener is: at most `sync_connections` at once (256: each
  other member links once), `sync_handshakes` of them in their handshake
  (32), a connection past either closed as it is accepted and the first of
  a run told to the node's audit, and a handshake it answers done within
  `sync_handshake` in all, however it is read; a node linking to another
  waits `sync_handshake` on each read (ADR-0031, amendment 2026-12-02). No
  node joins the sync plane from its configuration yet; the keys are read
  and held.
- **`connect_retransmit`** and **`connect_retransmissions`**: how every
  TCP connect the node's process makes — to a Storage node, another
  member, a Send Location's far end — sends a SYN nobody answered again:
  after `connect_retransmit` (a second, RFC 6298's initial retransmission
  timeout), then after twice the wait before, at most
  `connect_retransmissions` times (once), all inside the connect's own
  timeout. A refusal, or a host the network says is unreachable, is
  answered at once and never asked again, so a stopped Storage node is
  passed over in a millisecond, not two seconds. The network's
  assumption: a lossy or distant one may want more sends or a longer
  first wait; one computer, where no SYN is lost on loopback, wants none
  sent again, which the System Tests' run on one computer says
  (`connect_retransmissions = 0`). Windows follows both keys, each wait at
  most 65,534 ms; Linux answers a refusal at once and sends a SYN again by
  its own schedule until the timeout, which stands (`net::connect`;
  ADR-0044, amendment 2026-11-14).

Durations are a whole number and `ms`, `s`, `m` or `h`, above nothing and
at most an hour. Which keys there are, their kinds, bounds and defaults are
the runtime's one declaration (`xmip-core-runtime`'s `tuning::TUNING`, in
`xmip-core`'s settings shape), and the table is read through it as a
technology reads a Location's settings: an unknown key, a value of the
wrong kind or outside its bounds is refused at startup phase 3, and by
`xmip_validate_v1`, in words.

## Where a node reaches Xmip Storage

Every node calls Xmip Storage — the nodes declaring the Storage role — for
all storage, never a database directly; a node without the role finds them
from a list of their addresses, tried round robin (`deployment-model.md`
section 7; `src/storage.rs`):

```toml
[storage]
nodes = ["storage-1.example:7443", "storage-2.example:7443"]
listen = "0.0.0.0:7443"
certificate = "tls/node.pem"
key = "tls/node.key"
anchors = "tls/anchors.pem"
```

- **`nodes`** lists distinct addresses in the same order on every peer.
  Without a witness, a primary lost without a handover is waited for.
  All peers must answer the crash election. A planned stop can hand over.
- **`witness`** is optional for exactly two peers. The same setting on
  both peers requires synchronous replication and an independent grant.
- **`listen`**: where a node declaring the Storage role serves Xmip Storage
  to the nodes reaching it, the node's address and the Storage plane's port
  (ADR-0067, amendment 2026-10-22); read by such a node alone, so one
  cluster-wide `[storage]` serves every node. One of several that names none
  is refused as it starts.
- **`certificate`**, **`key`** and **`anchors`**: all three or none — what
  the node presents over Xmip's mutual TLS to the Storage nodes it reaches,
  and serving to the nodes reaching it, and the authority the other end's
  certificate must reach, the cluster's own (`New-XmipCertificate -Node`).
  Paths are relative to the configuration file. A node listing Storage
  nodes and naming none of them is refused as it starts, in words.

### Ownership and the witness role

A single embedded store owns its data locally. For automatic takeover
after unexpected primary loss, the database administrator may configure
the same witness on both embedded stores. Omitting it retains planned
handover and waits for a missing primary.
Database-managed availability groups have their own membership and election
rules. Their replica count cannot be inferred from the number of Xmip nodes.

```toml
[storage.witness]
address = "arbiter.example:7443"
set = 17
```

Use a separate Xmip node declaring `roles = "witness"`, its own durable
local database, `[storage] listen`, certificate, key and anchors. On that
node's standalone file omit `nodes` and `witness`. Cluster slicing does this
for a witness-only node. A node combining witness and message roles must
use its own local database for grants and the listed stores for Messages. Allow the
pair's identities through mutual TLS. Give each pair its own positive
32-bit set number on that endpoint. Reserve that database for arbitration.
Do not place the witness behind a load balancer with independent databases.
Keep its clock stable and its claim database intact. Stop both peers
before changing the authority or enabling the option on an existing pair.

The primary calculates its witness renewal interval separately from failure
detection. It starts at a quarter of the current Storage silence interval.
It allows more time when four measured witness round trips would take
longer, capping that allowance at `storage_timeout`. Slow replies raise
the estimate immediately. Each faster reply can lower it by up to a quarter.
Set `storage_witness_renew` in `[tuning]` on both peers to override the
calculation. Allow time for network delays, durable writes and startup.

The writer stops serving three renewal intervals after starting its last
successful request. The witness reserves ownership for six intervals from
the grant and never shortens an existing reservation. For example, with
two seconds of silence and fast replies, the writer renews every half
second and the witness reserves three seconds. Network and startup time
add to the observed handover. Losing the witness eventually fences the
writer even if both disks are healthy. A witness stores arbitration
metadata only.

When another writer holds the reservation, the witness replies with the
remaining duration on its own clock. A standby checks the peer during that
wait. It follows a returning primary and otherwise requests a fresh grant.
The remaining duration is a scheduling hint. It grants no ownership.

By default the standby caps each reservation wait at the current Storage
silence interval. Set `storage_witness_retry` in cluster or node `[tuning]`
to override that cap independently of renewal. For example, `"750ms"`
allows an earlier recheck of a longer reservation. A short reservation
still takes precedence. The heartbeat paces retries when a reservation
has almost expired or no estimate is available. Reducing the cap can
increase arbitration traffic.

Upgrade the witness endpoint before upgrading the Storage peers. It still
accepts ordinary claims from older peers. A new peer requires support for
the reservation request to acquire ownership and fails closed without it.

A promoted writer can serve reads before its standby returns. Without a
confirmed standby it refuses a new engine write immediately. Once a write
starts, the writer still waits for the standby to persist that position.
A timeout at this stage leaves the outcome uncertain. Reconcile the original
Journey ID before retrying. The witness never counts as a data copy.

## Through which proxy a node reaches, and whom it accepts through: `[proxy]`

The owner, 2026-12-09: *Xmip may reach, but firewall and proxy settings
make the rules for reach of Xmip*, and *Reach or accept*. The proxy every
crossing of a node reaches through is the infrastructure's: the first of
these naming one decides, and every crossing reaches within it, never
around it (ADR-0079; `src/proxy.rs` and the proxy library):

1. **`[proxy] reach`**, where IT names the node's proxy in Xmip's own
   configuration;
2. **the environment**: `HTTP_PROXY`, `HTTPS_PROXY`, `ALL_PROXY` and
   `NO_PROXY`, the lower-case name read first, as curl reads them;
3. **the platform's own setting**: WinHTTP's on Windows
   (`netsh winhttp show proxy`), `scutil --proxy` on macOS; Linux has none
   beyond the environment.

Xmip Storage, the operate plane and the cluster's other planes are inside
the cluster and reached directly.

```toml
[proxy]
reach = "http://proxy.example:3128"            # or socks5://; where IT names the node's proxy here
bypass = ["erp.internal.example", "10.0.0.0/8", ".example.net"]
user = "xmip"                                   # the proxy's login, where it asks one
secret = "proxy-login"                          # the secret holding its password

[[proxy.trusted]]
name = "front door"
addresses = ["lb1.example", "192.0.2.0/28"]     # names resolved as the node starts
tells = "proxy-protocol"                        # forwarded, x-forwarded-for or proxy-protocol
tls = "xmip"                                    # where TLS from the far end ends: xmip or proxy
```

- **`reach`**: `http://host:port` (HTTP CONNECT) or `socks5://host:port`,
  never a login in the URL, which is refused without quoting it. TLS to the
  proxy itself is open problem 470; TLS to the far end is Xmip's own, end
  to end, through either.
- **`bypass`**: the far ends let past the proxy, as `NO_PROXY` writes them:
  a name and every name under it, `.name` for those under it alone, a
  `*`-pattern, an address or a network, each with `:port` where it is one
  port's alone, and `*` for every far end.
- **`user`** and **`secret`**: both or neither, and only with `reach`. The
  password is the secret's, set with
  `Set-XmipSecret -Name proxy-login -Kind password -Value $Password` and
  read from Xmip Storage as each tunnel opens; never written here.
- **`[[proxy.trusted]]`**: the reverse proxies and load balancers trusted
  in front of the node's Receive Locations, declared once. A connection
  from one that tells by the PROXY protocol v2 is for the far end its
  header names, and is refused where the header is not there; a request
  from one that writes `Forwarded` (RFC 7239) or `X-Forwarded-For` is
  identified by the first hop that is no trusted proxy (the ip identifier).
  A header can be read only where TLS ends at the proxy, `tls = "proxy"`.
  In the cluster's file, entries merge by `name` as other named tables do.

The Firewall & Proxy Report sets these beside what the configuration needs to
reach and accept: each outbound crossing reached through a proxy, bypassing
it, or directly, and each inbound crossing accepted through a trusted proxy
or not.

## Where each data domain is kept: `[runtime]`, `[administration]`, `[audit]`

Xmip Storage keeps three databases, one to each data domain, and each is a
table of its own, its `storage` and its `connection` (`src/database.rs`;
the owner, 2026-10-10: *I would do it like runtime, storage, connection
string. Same for audit and administration*, and *Yes, better*). Each may be
on another technology and another server:

```toml
[runtime]
storage    = "postgresql"
connection = "host=db-1.example port=5432 dbname=xmip_runtime user=xmip_storage"

[administration]
storage    = "mssql"
connection = "Server=tcp:sql-1.example,1433;Database=xmip_administration;User Id=xmip_storage"

[audit]
storage    = "sqlite"
connection = "D:/Xmip/data/storage/audit.sqlite"

[storage.database]
password     = "xmip-storage-database"       # a secret's name, never the password
trust_anchor = "../config/database-authority.pem"
```

- **`storage`**: `rocksdb`, `sqlite`, `postgresql`, `mssql` or `mariadb`.
  Embedded, the runtime database is `rocksdb` and the administration and
  audit databases `sqlite` (ADR-0015, amendment 2026-10-01).
- **`connection`**: on an embedded engine, the store's path, relative to
  this file; on a database server, the server's own connection string —
  `host=<host> [port=<port>] dbname=<database> [user=<login>]` for
  PostgreSQL, `Server=[tcp:]<host>[,<port>];Database=<database>[;User
  Id=<login>]` for SQL Server, `Server=<host>[;Port=<port>];
  Database=<database>[;User=<login>]` for MariaDB, the port the server's
  own (5432, 1433, 3306) where it is left out. Nothing else is written in it: no password, no option.
  Two domains naming one database on one server are refused: the three are
  separate.
- **A table left out** is the embedded Storage node's own, under the data
  directory: the runtime database `rocksdb` at `<data>/storage/runtime`,
  the administration database `sqlite` at
  `<data>/storage/administration.sqlite`, the audit database `sqlite` at
  `<data>/storage/audit.sqlite`.
- **`[storage.database] password`**: where a domain names a database
  server, the name of the secret the login's password is kept under,
  resolved through the key home (ADR-0063 clause 4); the password is never
  written here.
- **`[storage.database] trust_anchor`**: the authority the server's
  certificate reaches, PEM, relative to this file; absent, the operating
  system's trust store. Xmip always speaks TLS to the database server.

A database server's backend is not built yet: a node naming one for a
domain is refused as it starts, in words. What a site's IT operators
install and run for it — the software, the scripts that make each
database and its roles, the settings Xmip depends on — is
`deploy/database/postgresql/README.md`,
`deploy/database/mssql/README.md` and
`deploy/database/mariadb/README.md` at the estate root.

## A Location's settings

What a transport takes beyond the address — a topic, a timeout, a queue —
and the contract a Stream is held to, with what that takes, are written on
the Location:

```toml
[[receive_locations]]
name = "orders"
address = "kafka://broker.example:9092"                # the scheme chooses kafka
contract = "xmip-core-contract-json-schema"     # optional

[receive_locations.settings]                     # the transport's
topic = "orders"

[receive_locations.contract_settings]            # the contract's
reference = "schemas/order.json"
```

Which settings there are is never written here, in `configure` or in the
language server: **every technology declares its
own** in its own crate — each setting's name, kind (text, integer, boolean,
duration such as `30s`, address, a secret's name, one of a list, or a table
of text by its key),
default or requirement, what it means, and whether a Receive Location, a
Send Location or both read it (ADR-0064, amendment 2026-09-26). A transport
declares them through `transport::Configured`, a contract through
`ContractFactory::settings`, both in the shape `xcore::settings`, and the
technology reads its settings through that same declaration.

`configure::location_problems` holds each table to its technology's
declaration, and `xmip_validate_v1` and `xmip_start_v1` report what it
finds for every Location, the node's own and every bound one: a setting the
technology does not declare, one declared for the other side only, a value
of the wrong kind or outside its range, and a required one left out — each
naming the Location, the technology and the setting — and
`contract_settings` given with no `contract`. A technology is held to its
declaration where the runtime carries it — a node carries each technology
it loads, as it loads it — and a node that starts refuses a Location whose
address's scheme no technology it was built with declares; the runtime's library answers which it
carries, and what each declares, through
`xmip_technology_catalogue_v1` (`xmip_operate.h` section 12), which the
VS Code extension's completion and hover read.

The `contract` a Location names is one of five steps every Receive and Send
Port and Location may configure — Prepare, Contract with `validate`,
Transform, and Promote on receive or Demote on send — the Location in its
Party's or endpoint's format, the Port in its one format (ADR-0031,
amendment 2026-10-05; `runtime-model.md` section 20 has the keys). A node
validates bounded Messages at a Receive Location and its Port, with the
Contract technologies its site names
([built, in the assembled service](../../../../doc/architecture/estate-map.md#arrival-validation)).
It refuses to start where a step names a technology the node was not built
with, where a Contract would decode without validating,
on a Location that takes large Messages, and on a Send Location.

## Compiled units: Prepare, Promote, Demote, Transformation and a flow

Prepare, Promote, Demote, a Transformation and a Work Process's flow are
compiled units a Module provides, and the configuration refers to them
(ADR-0066, amendment 2026-10-22; the owner: *They are compiled units. They
just have to be referred to in the VS Code extension, ending up in the TOML
configuration.*). A unit is a function; a step entry is a call to it with
arguments:

```toml
# a complete node file
roles = "receiving, work-processing, sending, storage"

[service]
name = "xmip-<node>"
cluster_name = "<cluster>"
node_name = "<node>"

[[modules]]
name = "codecs"
start = true
[modules.manifest]
capabilities = []
offline = true                        # required: Xmip uses only what works offline
[modules.manifest.identity]
name = "codecs"
version = "1.0.0"                     # the version the configuration pins
[modules.manifest.entrypoint]
library_path = "codecs.dll"
[[modules.manifest.units]]
name = "Codec"
capability = "prepare"                # prepare, promote, demote, transform, work-process, validate, debatch
stages = ["receive", "send"]          # handed the one it is called at
offline = true
[[modules.manifest.units.settings]]
name = "format"
kind = "choice"
choices = ["gzip", "zstd"]
presence = "default"
default = "gzip"
meaning = "How the Stream is compressed."

[[preparation_steps]]
name = "Unzip"
module = "codecs"
unit = "Codec"
settings = { format = "gzip" }

[[receive_locations]]
name = "drop"
address = "/var/xmip/in"
prepare = ["Unzip"]                   # Preparation Steps, in order
[receive_locations.accept]
mechanism = ["circumstance"]
transport = "claimed"
```

- **A unit** is declared in its Module's manifest: its name, its
  capability — never read from its name — the stages it serves, `receive`,
  `process` and `send` in the message path's own words, that it works
  offline, and what a call may give, each setting with its kind, presence,
  default, words and meaning, as a technology declares a Location's
  settings. Promote serves `receive` alone, Demote `send` alone, and
  Debatch `receive` and `process` alone (ADR-0066, amendment 2026-10-27). A
  prepare unit at a stage is a Receive, Process or Send Preparation; a
  Transformation is never a Preparation.
- **A call** is an entry of `[[preparation_steps]]`, `[[promotions]]`,
  `[[demotions]]`, `[[transformations]]` or `[[debatches]]`, here or in a Xmip
  Application's section: `name`, `module`, `unit` — of the list's
  capability — and `settings`, read through the unit's declaration. A Work
  Process names its flow with `module`, `unit` and `settings`, a
  `work-process` unit serving `process`.
- **An attachment** names calls of its own document: `prepare = [...]`, in
  order, `transform`, `promote` and `debatch` on a Receive Port or Location
  and `demote` on a Send Port or Location; receive runs the Location's, then
  the Port's, send the Port's, then the Location's. A unit is attached only
  at a stage it serves. A Debatch splits the received Message after Prepare
  and Message creation, before the Contract, all or nothing, its records
  routed in their inbound order once every one is split and validated
  (ADR-0031, amendment 2026-10-27).
- **Refused in words** by `xmip_validate_v1` and as a node starts
  (`step::problems`): a module or unit that does not say `offline = true`,
  a module no `[[modules]]` declares, a unit its manifest does not declare
  or declares as another capability, a stage that is none or listed twice,
  settings the unit's declaration refuses, an attachment naming no call, a
  unit attached at a stage it does not serve, a Promotion or a Debatch on
  send. A node opens every attached call as it starts and refuses to start
  where one does not open: a unit no opened module holds, a chain whose
  formats do not fit, or, on a Port or Location that takes large Messages,
  any call but a Debatch by a delimiter and what follows it.
- **A path's namespaces**: Promote and Demote, the standard module's
  units, read a value through a `language`, an `expression` and, beside
  them, a `namespaces` table binding each prefix the expression uses to its
  URI. A prefix means the URI this table gives it, never the one a Message
  happens to declare: `/o:order` reads a document that writes the order
  namespace as `ord:` or as its default namespace, at the root or below it,
  and not one that binds `o` to another URI. The table is held to be text
  by its key with the rest of the call's settings; a prefix it does not
  bind is refused, naming the prefix, as the path compiles when its step
  is opened (`xmip-core-unit`), and a language with no namespaces, or
  `language = "context"`, refuses a table that binds anything (ADR-0066,
  amendment 2026-11-08).

  ```toml
  [[promotions]]
  name = "OrderNumber"
  module = "xmip"
  unit = "Promote"
  settings = { property = "OrderNumber", language = "xpath", expression = "/o:order/o:id", namespaces = { o = "urn:example:order" } }
  ```

- **Assignment is not configured**: a Work Process's compiled code assigns
  (the owner, 2026-10-22).

## What a Receive Location accepts

A Receive Location declares the **closed set** it authenticates (ADR-0019
clause 1): the mechanisms, each by the name its mechanism declares, and,
where it takes named Parties alone, those Parties, each by its name in
`[[parties]]`:

```toml
[[parties]]
id         = "<a UUIDv7, minted once with the Party>"
name       = "<party>"
identities = [
  { mechanism = "mutual-tls", purpose = "receive", value = "CN=<party>.example" },
  { mechanism = "username", purpose = "receive", value = "<party>", secret = "<party>-password" },
  { mechanism = "ssh-key", purpose = "send", value = "xmip", secret = "<party>-sftp" },
]

[receive_locations.accept]
mechanism = ["mutual-tls", "oauth2"]
party     = ["<party>"]
```

**A Party is written with its `id`**, a UUIDv7 minted once when the Party
is written and never derived from where it stands in the list (the owner,
2026-10-19): it is what a verified identity resolves to, what a filter's
`xmip.party` holds and what the audit records. Every surface that writes a
Party writes one — the designer mints it as it adds the Party — and a
Party without one, or with one that is not a UUIDv7 or is another Party's,
is refused in words as the node starts. **Each identity states its
mechanism and its purpose** (the owner, 2026-10-19; ADR-0019 clause 4): the
mechanism that verifies it, by the name it declares, and whether it is for
`receive` — matched against what arrives — or `send` — what Xmip presents,
naming the `secret` it presents by name, never the secret itself. A `send`
identity without a secret, and a mechanism that
neither the node's authenticators nor Xmip declare are refused in words as
the node starts (ADR-0019, amendment 2026-11-06).

**A Party, a designed Receive Location and a designed Send Port may each name
whom to ask about it**, `contact = "erp-support@party-x.example"`: a person or
a group, by a name, an e-mail address or a directory's entry. The health of a
Receive Location, a Send Port and its Send Locations says it on every surface,
its Party's where it names none itself. It grants nothing. One that is empty,
has a space around it or a control character in it, or is longer than 254
characters is refused in words as the node starts.

An identity presented by any other mechanism is refused at authentication,
and never tried against the rest. A verified identity resolves to the Party
holding its value under the mechanism that verified it, for `receive`;
where `party` is given, one resolving to another Party, or to none, is
refused at authentication too, and audited with its claim. A Receive
Location that gives no `accept` takes nothing — an unconfigured endpoint is
closed, not open — and one receiving from something that presents nothing,
a drop folder or a raw socket, accepts `circumstance`: the circumstance is
the transport identity, implied by where the Stream came from, and every
build of `xmip-service` verifies it (ADR-0019 clause 7; the owner,
2026-10-19). A circumstance is claimed, never proven: nothing stands behind
a folder. One receiving over plain TCP, MLLP or UDP accepts `ip`, the address
its sender connected from, `claimed` too, since anyone may write one. One
taking a user and password, in an HTTP `Authorization: Basic` header say,
accepts `username`, and one taking an API key `api-key`: each is proven by the
secret the Party's `receive` identity names,
`{ mechanism = "username", purpose = "receive", value = "party-x", secret = "party-x.password" }`,
a `password` secret read as each Stream arrives, so one changed counts at
once. **`transport` and `message` are the weakest verdict the Location
takes on each layer** — `proven`, `vouched` or `claimed` — and `proven`
where absent (ADR-0019, amendment 2026-10-31), so a drop folder writes
`transport = "claimed"` and a Location taking an X12 interchange's sender
writes `message = "claimed"`. A verdict short of it is refused before any
policy is asked, and audited. A node that starts one refuses a mechanism no authenticator it
was built with verifies, and a Party no `[[parties]]` declares. A Send
Location presents an identity and accepts none, so `accept` on one is
refused. Where
the node is built with the `location` policy, each Receive Location it
starts admits what its `accept` takes, and each Send Location it starts is
admitted for what reached it (the owner, 2026-10-19); without a policy,
nothing is permitted.

**A file Send Location's address names a directory**, and each Message is
written there under the name it was received under, `file.name` in its
context, which a file Receive Location writes (ADR-0024, amendment
2026-10-20); a Message carrying none is written under the pattern the Send
Location's `name` setting gives, `{message}` in it the Message's
identifier, or under the identifier alone where it gives none (the owner,
2026-10-21; ADR-0024, amendment 2026-10-21):

```toml
[applications.send_ports.settings]
name = "order-{message}.edi"
```

**Every Send Location that writes a named thing names it so** (ADR-0024,
amendment 2026-12-02): FTP, SFTP, SMB, NFS, WebDAV, S3, Google Cloud
Storage and Azure Blob by `file.name`, the same `name` pattern or the
identifier. Their address names the server — FTP's with its directory —
the endpoint or, for WebDAV, the collection, and their settings where each
Message goes: SMB's `share`, NFS's `export`, and the object stores'
`bucket` or `container` with the `prefix` each name is put under, which a
Receive Location takes from too.

```toml
[[applications.send_ports]]
name = "Billing"
address = "aws-s3://https://s3.eu-north-1.amazonaws.com"
[applications.send_ports.settings]
region = "eu-north-1"
bucket = "billing"
prefix = "out/"                  # out/order-1001.edi, for order-1001.edi dropped in
name = "order-{message}.edi"     # out/order-<identifier>.edi, for one received otherwise
```

**`mutual-tls` over tcp.** A tcp Receive Location whose settings say
`tls = true` terminates TLS on every connection: it presents the node's
`[provision.receive]` certificate and, where that table gives `anchors`,
refuses a client whose certificate does not reach them before a byte of
content is read. What the handshake proved — the certificate's subject,
issuer and fingerprint — is what the first gate claims as `mutual-tls`. A
Location saying `tls = true` on a node with no `[provision.receive]` is
refused as the node starts.

## Binding a Xmip Application

A node runs the integrations developers design as Xmip Applications
([`application.md`](application.md), ADR-0064). The Application holds the
design and nothing of an environment; the node's configuration **binds**
it: which Application it runs, and the environment's side of what it
declares — each Receive Location's and Send Port's address,
the secret it names and the node that takes it, as BizTalk's
bindings do. The same route is never written again per node.

```toml
[service]
name = "xmip-<node>"
cluster_name = "<cluster>"
node_name = "<node>"

[[applications]]
name = "Orders"                       # its [[xmip_applications]] section's name

[[applications.receive_locations]]
name = "OrdersDrop"                   # declared by the Application
node = "<node>"                       # the node that takes it
address = "/var/xmip/in/orders"

[[applications.receive_locations]]
name = "OrdersApi"
node = "<node>"
address = "http://xmip.example:8080/orders"  # http://: a receive does not terminate TLS yet

[[applications.send_ports]]
name = "Billing"
node = "<another>"
address = "https://orders@billing.example/orders"
secret = "billing-api"                # a secret's name, never the secret

[[applications.send_ports]]
name = "Ledger"
node = "<another>"
address = "/var/xmip/out/ledger"
```

A binding binds the Application the configuration holds as its section of
the same name, `[[xmip_applications]]`: the cluster's one `cluster.xmip`
writes it, and the slice gives it to the nodes that bind it
([`cluster-configuration.md`](cluster-configuration.md)). `<cluster>`,
`<node>` and `<another>` stand for the names whoever runs the cluster
chooses.

A bound Location has a Location's own shape (`ConfiguredLocation`: `name`,
`start`, `address` and the optional `secret`, `party`, `contract`,
`settings`, `contract_settings`, `encoding`, `accept`, `correlation` and the
attachments `prepare`, `transform`, `promote`, `demote` and `debatch`) and
one more key, `node`. The binding is the same on every node of the
cluster; each node takes what names it. From `module/platform/configure/src/binding.rs`:

- **`binding_problems`** checks what a binding says: a name, the section of
  its name held and its design sound, and every bound Location's name, node
  and address, none bound twice. `xmip_validate_v1` reports these for the
  text an editor holds.
- **`bind`** joins the bindings to the Applications they name and takes
  what this node runs: the bound Receive Locations and Send Ports whose
  `node` is this node's `node_name`, the Send Ports as the Send Locations
  they leave by, the Receive Ports those Receive Locations are at with
  each Location's depth, the Send Ports as designed with
  their policy, every Subscription of every bound Application and every
  Send Port Group, which a Subscription routed to a group reaches. It
  refuses an Application the node was not given, a bound Application's own
  problems, a Location the Application does not declare, and a Subscription
  id or Location name two of them would put on the node twice.

The runtime builds its execution tree from what `bind` answers
(`build_execution_tree`), and `xmip_start_v1` reads each bound Application
from its section in the configuration. Each
Subscription's filter — one line of Xmip's expression language, such as
`filter = 'message.MessageType == "Order" && !(message.Amount > 1000)'` — is compiled as its
Application is read, so a node binding an Application whose filter does not
compile is refused as it starts, not at its first Message (ADR-0066).

`configure::parse_toml` reads the document, and it is the only reading of it:
the runtime's `xmip_validate_v1` validates through it, and every surface — the
language server, `xmip validate`, `Test-XmipNodeConfiguration` — asks the
runtime rather than judging for itself.
