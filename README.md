# edgbaston

Open-core interoperability layer used thousands of times a day over the last 10 years to standardise healthcare systems in the UK. Exposes **FHIR** and **openEHR** endpoints on top of legacy systems like EMIS and SystmOne as well as many others.

## Quick Start

```bash
cargo run --bin edgbaston-demo
```

The demo server loads `settings.toml` (`examples/settings.example.toml`) and listens on `http://127.0.0.1:8080`.

## Try It

### FHIR R4B

```bash
curl -s http://127.0.0.1:8080/IM1/DEMO/FHIR/R4/Patient/9990000001 | jq
curl -s "http://127.0.0.1:8080/IM1/DEMO/FHIR/R4/Patient?contains=Doe" | jq
curl -s "http://127.0.0.1:8080/IM1/DEMO/FHIR/R4/Schedule?start=le2026-05-02" | jq
```

### openEHR RM 1.1.0

```bash
curl -s http://127.0.0.1:8080/IM1/DEMO/openEHR/v1/Template | jq
curl -s http://127.0.0.1:8080/IM1/DEMO/openEHR/v1/Patient/9990000001 | jq
```

## Partner Overlays

Customise output mappings at runtime by enabling `[mapping_config]` in `settings.toml`:

```toml
[mapping_config]
fhir_overlay_dir = "examples/mappings/fhir/overlays/example_partner"
```

Overlays merge `value_maps` and `root` keys into the base JSON specs (see `examples/mappings/fhir/overlays/example_partner/patient.json`).

## Tests

```bash
cargo test --workspace
```

## Licence

MIT — see [LICENSE](LICENSE).
