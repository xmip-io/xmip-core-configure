# Promote an Integration between environments

Build the portable design once. Keep a separate binding profile at each site.
Use the same Party name for every Location that communicates with that Party.
A Receive Location names the allowed source Parties in `accept.party`. A Send
Port or Location names the destination in `party`. One Party can serve both
directions. The environment owns its identities and resolves their Secrets.

## Offline promotion

Export the design once. At the target, stage a new configuration for review.
Every command below needs a fresh output path. The current configuration stays intact.

```powershell
xmip integration export Dev.xmip 'Order to cash' Orders.toml
xmip integration bindings Production.xmip Orders.toml Current.bindings.toml
xmip integration import Production.xmip Orders.toml Candidate.xmip Production.bindings.toml
```

Omit the profile on import to keep the target's existing bindings. The bindings
command extracts the explicit settings already present at the site. Keep that
file local. Use the same package and profile from PowerShell as follows.

```powershell
Export-XmipIntegration -Path Dev.xmip -Name 'Order to cash' -OutFile Orders.toml
Import-XmipIntegration -Path Production.xmip -Package Orders.toml -OutFile Review.xmip `
    -Bindings Production.bindings.toml -Values Production.values.toml
```

Use `-Values` only with a profile that declares variables. Both cmdlets accept
`-WhatIf` to preview file creation. Run the import to check the design.

In VS Code, right-click the source configuration and choose **Export Integration
with Dependencies…**. Select the Integration and a new TOML file. On the target,
use **Export Integration Bindings…** to inspect site settings or **Import Integration
for Review…** to select a package and optional site files. Compare the candidate
with the target in the diff editor. The extension requires the Xmip language
server and a runtime library with `xmip_integration_v1`.

## Site profiles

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
xmip integration import Production.xmip Billing.toml Candidate.xmip `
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

## Preview a cluster with environment values

In the VS Code designer choose **Xmip: Apply Environment Values for Review…**.
Select the values file and a new output file. Compare the candidate with the
source before using it. The CLI and PowerShell use the same preprocessor.

For example, the design can contain an explicit value reference.

```toml
[service]
short_name = { variable = "cluster_code" }

[nodes.<node>]
roles = "receiving"
```

Supply the value from a separate TOML file at the target site.

```toml
[variables]
cluster_code = "Trial"
```

Choose one of these commands to create a review copy.

```powershell
xmip integration preprocess Design.xmip Site.toml Review.xmip
Resolve-XmipEnvironment -Path Design.xmip -Values Site.toml -OutFile Review.xmip
```

Only explicit inline references are replaced. Strings, integers, floats and
booleans retain their types. A string containing placeholder text stays literal.
A missing variable or a table or array supplied as a replacement stops the
operation. Keep credentials at the target with the Party. Use ordinary
configuration validation and Reports to review the resulting field values.

This step leaves the source file and the inventory of nodes in place.
It creates a separate file for review without provisioning or publishing.
Changing the number of nodes between environments remains open.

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
to a Party binding. A setting travels only where the transport, contract or
module unit that takes it declares it, and declares it no Secret. Any other is
refused by its name, never with its value. An address travels without user
information, and with a query parameter only where its transport declares it.
Review the values of declared settings and expressions for sensitive literals
before distribution. The tool cannot identify data embedded in them.
Protect the staged candidate like the target because it retains local settings.

## Conflict handling

Identical definitions are reused. The importer refuses inconsistent versions,
missing required modules, conflicting definitions and incompatible Party
directions. It identifies changed fields without printing their values.
Resolve the differences in source control and run the comparison again.
The tool stages configuration only. It never deploys, restarts or activates a node.
