# Published T/I section temperature benchmark: literature search

Bounded search done 2026-12-07 (about 8 searches and 5 page fetches) for a published
reinforced-concrete T or I section temperature field under ISO 834, usable as a
validation reference for M2.4.

| # | Citation | URL | Access | Contents | Verdict | Reason |
|---|----------|-----|--------|----------|---------|--------|
| 1 | Buildings 2023, 13(2), 436, "Fire Resistance of Reinforced Concrete T-Beams with Circular Web Openings" | https://mdpi.com/2075-5309/13/2/436 | Open access | T-beam, web 200×400 mm, flange 600×100 mm, ISO 834 tests; h = 25 exposed, 9 W/m²K lumped unexposed, ε = 0.7, moisture 2.32 %, density 2441.5 kg/m³; EC2 properties given only as graphs; temperatures mostly in figures (Figs. 9, 10, 16), rebar temperatures at failure only (Table 5); sections with and without openings mixed | Partial, not digitized | Experimental scatter, different moisture, density and unexposed boundary condition from Calcina's defaults, unreadable figures |
| 2 | Fire Safety Journal 2015, continuous HSS RC T-beams under ISO 834 | DOI 10.1016/j.firesaf.2015.09.001 | Snippet only, likely paywalled | Unknown | Unverified | Not opened |
| 3 | SAFIR validation against DIN EN 1992-1-2/NA Annex CC (ULiège, 2018) | https://engineering.jhu.edu/safir/wp-content/uploads/2024/10/validation_of_safir_through_the_din_en_1992-1-2_na.pdf (403); related open papers https://orbi.uliege.be/bitstream/2268/223208/1/SiF18-ferreira_paper_submitted.pdf and https://mars.jhu.edu/wp-content/uploads/2018/10/2018SiF-Ferreira_et_al-SAFIR-validation.pdf (not opened) | 403 / not opened | No T/I thermal case seen | Unverified | Could not read the primary document |
| 4 | Wickström, *Temperature Calculation in Fire Safety Engineering*, Springer 2016 | https://link.springer.com/book/10.1007/978-3-319-30172-3 | Paywalled | Unknown whether it has a concrete T example | Unverified | Reopen if accessible |
| 5 | TASEF-2 report (Wickström, Lund 1979) | https://lup.lub.lu.se/search/files/4417069/1257259.pdf | Open | Examples are steel and composite sections | Rejected | No RC T/I section |
| 6 | fib Bulletin 46 (2008) | n/a | Paywalled | Contents show no temperature-profile annex | Rejected | Bulletin 108 not examined |
| 7 | EN 1992-1-2:2004 Annex A; prEN 1992-1-2:2023 | n/a | Standard text | 2004 Annex A has only slab, rectangular beam and column; the 2023 draft was not checked for non-rectangular profiles | 2004 rejected; 2023 open | Reopen if accessible |
| 8 | Others | n/a | n/a | Rectangular-beam and column studies; an ASTM E119 T-beam deck of unclear provenance | Rejected | Wrong geometry or provenance |

## Conclusion

No reliable published T/I case was found. M2.4 validation relies on mesh convergence and
the discrete energy balance (`crates/core/tests/tee_convergence.rs`, `tee_energy_balance`
in `thermal2d.rs`). Reopen as a separate task if Wickström 2016 or EN 1992-1-2:2023
becomes accessible. A code-to-code comparison with SAFIR or TASEF is an option, but it
is not a published reference.
