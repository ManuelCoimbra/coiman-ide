# Proposed Architecture for CM Integration

**Status:** Design document. The options below are not approved until recorded in [DECISIONS.md](DECISIONS.md).

## 1. Relevant current architecture

Coiman is a Cargo workspace. Its documented architecture separates:
- `crates/coiman-core`: editor model and services without graphical interface dependencies.
- `crates/coiman-ide`: egui application and integration of features into the interface.
- `crates/coiman-plugin`: plugin publishing tool.
- `plugins/`: separately developed WebAssembly extensions.

CM integration must respect this separation. The first pilot must not introduce CM dependencies into `coiman-ide` or change the plugin system.

## 2. Responsibility boundaries

**Rust**
- Maintains the application lifecycle.
- Controls integration with the editor and system services.
- Validates requests and responses.
- Decides when to run or disable a component.

**CM**
- Implements only the logic assigned to the experimental component.
- Does not directly access the IDE's internal state.
- Communicates through an explicit contract.

In the trial of DEC-030 it is the other way round: CM has the window and the lifecycle, and Rust is a library with functions in C's form. Its rules are in
[CM_APP_PLAN.md](CM_APP_PLAN.md#who-does-what).

## 3. Integration options

| Option | Benefit | Cost or risk |
|---|---|---|
| Separate process | Isolation and simple replacement | Start-up, IPC and packaging |
| Native library | Lower communication overhead | ABI, memory and compatibility |
| C ABI | Established interface between languages | Additional layer and ownership rules |
| WebAssembly | Isolated execution model | API and runtime integration |

The first proof of concept should compare the separate-process option against actual requirements. Do not select a permanent option without measurements.

## 4. Proposed pilot flow

1. Rust code prepares a request.
2. The adapter validates the request.
3. The CM process receives the message.
4. The CM component executes the operation.
5. The process returns a structured response.
6. Rust validates the response and converts it to internal types.
7. If a failure occurs, Rust applies the defined error behaviour.

## 5. Isolation and failures

The process must have:
- Configurable timeouts.
- Message size limits.
- Controlled shutdown.
- Handling for missing or terminated processes.
- Error messages that avoid unnecessary sensitive data.
- A way to disable the component.

A separate process is not, by itself, a security sandbox.

## 6. Memory and data

Do not share pointers or references between runtimes in the first experiment. Data crosses the boundary through serialized messages.

Each side is responsible for the memory it creates.

## 7. Build and distribution

The pilot must build outside the normal workspace. Cargo, scripts and workflows should only be updated after approval.

Distribution must account for every platform supported by Coiman. Do not assume the CM compiler or runtime is equally available on Windows, Linux, macOS and Android.

## 8. Project constraints

Integration must not introduce network dependencies into the workspace. It must respect the project's existing dependency controls.

## 9. Open questions

- How should the CM compiler be located on each platform?
- Can the CM runtime be distributed with Coiman?
- What is the process start-up cost? About 1.4 ms on Linux ([COMPARISON.md](COMPARISON.md#other-costs)).
- How should persistent processes be managed?
- How should the protocol be versioned? The experiment has a number in each message ([INTEGRATION_PROTOCOL.md](INTEGRATION_PROTOCOL.md)).
- What should happen when a component fails? In the experiments, Rust gets an error and goes on. What the editor then does is open.
- How can Android be tested without compromising the current distribution?
