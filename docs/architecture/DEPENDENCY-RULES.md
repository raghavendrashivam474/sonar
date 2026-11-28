# SONAR — Dependency Rules & Anti-Pattern Restrictions

**Effective Sprint:** S6.0.2  
**Status:** Approved Contract  

---

## 1. Permitted Dependency Flow

The SONAR architecture strictly enforces the following dependency directions. A layer may only depend on layers below or beside it as explicitly authorized:

```
[ Presentation Layer ] ─────────► [ Application Layer ]
│
┌─────────────────────┴─────────────────────┐
▼ ▼
[ Domain Layer ] [ Infrastructure Layer ]
▲ │
│ │
[ Audio Engine ] ◄────────────────────────────────────┘
│
▼
[ Platform Layer ]
```

---

## 2. Hard Anti-Patterns (Compiler & Review Enforced)

| Anti-Pattern | Description | Severity | Enforcement |
|---|---|---|---|
| **Direct Hardware Access from UI** | UI widgets directly calling CPAL audio streams or writing to ring buffers | **FATAL** | Architecture Review & Code Isolation |
| **Real-Time Memory Allocation** | Invoking heap allocation (`malloc`, `Vec::resize`, `Box::new`) in CPAL callback | **FATAL** | Zero-allocation tests & static code review |
| **PCM Transport over FFI Bridge** | Passing raw PCM audio buffers through Flutter Rust Bridge / JNI | **FATAL** | Interface Review |
| **Synchronous Network I/O in Audio Thread** | Performing HTTP requests or DB reads on the decoder or audio thread | **FATAL** | Async/Thread separation |
| **Domain Dependence on Infrastructure** | Domain entities importing SQLite, reqwest, or crossterm | **FORBIDDEN** | Cargo feature boundaries |
| **Circular Subsystem Dependencies** | Audio engine calling application orchestrator directly | **FORBIDDEN** | Trait abstractions & callbacks |
