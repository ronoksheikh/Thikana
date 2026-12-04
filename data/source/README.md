# Geographic source snapshot

These files are from [nuhil/bangladesh-geocode](https://github.com/nuhil/bangladesh-geocode), repository commit `c4b950b5cd2a65d42d75b12f7fad459e12777df6` (2026-11-12), accessed 2026-12-04. They are covered by the accompanying upstream MIT LICENSE. Upstream record IDs are retained in the source files. The repository describes a geographic dataset; it is not an authoritative government source, and its records have not been independently verified. Some records may contain errors or outdated names.

`prepare` maps source districts by English name into `data/districts.json`, including an explicit mapping for Chapainawabganj. Source upazilas and unions are associated with their source parent district. Standalone aliases that occur in multiple districts are used as Unknown examples rather than labeled as a single district. The split hashes English locality names before generating examples; this is a partial grouping strategy and does not ensure independence of Bengali aliases, overlapping district names, hierarchical neighbors, or spelling families.

## Additional snapshot: Bangladesh Locations Dataset

`hedaet-places.json` is a reduced snapshot of the district, upazila/city-thana, area, alias, and postal-code fields from [HedaetShahriar/bangladesh-locations-dataset](https://github.com/HedaetShahriar/bangladesh-locations-dataset), commit `0d3116a7f59be5b2450742432805df2ab505043e`, dataset version 1.5.0, accessed 2026-12-04. The upstream MIT license is in `hedaet-LICENSE`; upstream provenance and limitations are in `hedaet-provenance.json`. The snapshot includes 5,180 records and 880 distinct nonempty postal-code strings, including 74 records marked as thanas. Postal codes are evidence signals, not proof of a valid or unique address.

This source explicitly derives parts of its hierarchy from the same database as the first source, and its records, aliases and postal codes have not been independently verified against official current records by this project. They are not independent evaluation ground truth. Some names and postal codes may be shared or conflicting. Rebuild the evidence index with `cargo run --release --locked --bin build_lexicon` after changing its inputs.

## Separate postal evaluation source

`postal-external.json` contains English and Bengali address fields and postal codes from [TanjidulIslamToha/bangladesh-postal-codes-database](https://github.com/TanjidulIslamToha/bangladesh-postal-codes-database), commit `6f03a2716a994b0ab42ea705eb76e4c06fd09cd9`, accessed 2026-12-04. The accompanying `postal-LICENSE` is the upstream MIT license. The `build_postal_eval` tool maps district names to the project's 64 labels and creates separate English, Bengali and postal-only tests under `evaluation/`. The external postal codes and district labels are not added to neural training, but they are included in the evidence index. Codes that conflict with the other geographic source are flagged as disputed and trigger rejection.

Because the source is used by the evidence index, the derived evaluation is not independent of the full inference system. It is a separate compilation whose postal codes and administrative names may overlap the training sources, and the project has not independently verified each record against a current authoritative source. They do not represent customer-address accuracy.

## Country-name evidence

`countries-en.json` and `countries-bn.json` are from [umpirsky/country-list](https://github.com/umpirsky/country-list), commit `bd490a163ae4709bbe4b54c4f638f24e032828d2`, accessed 2026-12-04. The upstream MIT license is retained in `countries-LICENSE`. The builder excludes Bangladesh and normalizes the remaining names into `data/foreign-countries.tsv`. Because foreign country names can also be local place names or unrelated text, their presence produces an uncertain result rather than a claim about where the address is located.
