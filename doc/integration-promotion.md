# Promote an Integration between environments

Build the portable design once. Keep a separate binding profile at each site.
Use the same Party name for every Location that communicates with that Party.
A Receive Location names the allowed source Parties in `accept.party`. A Send
Port or Location names the destination in `party`. One Party can serve both
directions. The environment owns its identities and resolves their Secrets.

## Offline build pipeline

Run the developer tool from the workspace with the dependencies available locally.
Each command creates a new file and refuses to overwrite an existing one.

```powershell
$tool = @('run', '--offline', '--locked', '-p', 'xmip-core-configure',
          '--example', 'integration', '--')
cargo @tool export Dev.xmip 'Order to cash' Orders.toml
cargo @tool import Production.xmip Orders.toml Candidate.xmip Production.bindings.toml
```

Omit the last argument to retain existing target bindings. To inspect explicit
bindings already in a site configuration, run the following at that site.

```powershell
cargo @tool bindings Production.xmip Orders.toml Current.bindings.toml
```

The binding file uses ordinary `[[applications]]` tables. For example, the
following site binds two Locations to one Party and supplies its own addresses.

```toml
[[applications]]
name = "Billing"

[[applications.receive_locations]]
name = "Receive orders"
node = "Inbound"
address = "https://inbound.example/orders"
accept = { party = ["ERP"] }

[[applications.send_ports]]
name = "Invoices"
node = "Outbound"
address = "https://erp.example/invoices"
party = "ERP"
```

## Native binding variables

Keep binding definitions under source control and select one values file for
each environment. The following profile uses typed references. Both Locations
refer to the same ERP Party. Only the environment holds its identities.

```toml
[[applications]]
name = "Billing"

[[applications.receive_locations]]
name = "Receive orders"
node = { variable = "inbound_node" }
address = { variable = "incoming" }
accept = { party = ["ERP"] }

[[applications.send_ports]]
name = "Invoices"
node = { variable = "outbound_node" }
address = { variable = "outgoing" }
party = "ERP"
start = { variable = "enabled" }
```

For example, the production site supplies `Production.values.toml`.

```toml
[variables]
inbound_node = "Inbound"
outbound_node = "Outbound"
incoming = "https://inbound.example/orders"
outgoing = "https://erp.example/invoices"
enabled = true
```

```powershell
cargo @tool import Production.xmip Billing.toml Candidate.xmip `
    Billing.bindings.toml Production.values.toml
```

Xmip resolves whole values in node, address, start, settings and contract
settings during import. It preserves TOML types. Missing variables and
incompatible field types stop the import. The design, Party names and
Subscription expressions are unchanged. No external preprocessor, shell
expansion or workstation environment variables are involved.

Keep credentials out of the values file. The local Party supplies the
identity and its Secret reference. Provision actual Secrets separately
through the site's approved Secret store.

## What moves

The package includes the selected design, its descendants, explicit
`depends_on` Integrations, embedded steps and referenced Correlations.
Shared designs appear once. Routing alone does not pull in another Integration.
For a subtree the parent must already exist at the target or travel in the package.

Module names and configured versions travel as requirements. Supply executable
modules and their manifests separately through the site's approved release process.
The tool compares configured versions. It does not probe installed binaries.
Review dependency and placement reports before activating any candidate.

Environment bindings, Party identity records and Secret stores stay outside the
package. A profile containing a direct Location Secret must first be converted
to a Party binding. Review free-form settings and expressions for sensitive
literals before distribution. The tool cannot identify arbitrary embedded data.
Protect the staged candidate like the target because it retains local settings.

## Conflict handling

Identical definitions are reused. The importer refuses inconsistent versions,
missing required modules, conflicting definitions and incompatible Party
directions. It identifies changed fields without printing their values.
Resolve the differences in source control and run the comparison again.
The tool stages configuration only. It never deploys, restarts or activates a node.
