//! Tests of the text form of one configuration. The property test in
//! [`portfolios`](super::portfolios) prints and parses random ones.

use std::num::{NonZeroU32, NonZeroU64, NonZeroUsize};

use super::super::Strategy;
use super::*;
use crate::heuristic::Timing;
use crate::local_search::Method;

#[test]
fn a_named_configuration_prints_as_its_id() {
    for (config, id) in Config::NAMED {
        assert_eq!(config.to_string(), id);
        assert_eq!(id.parse(), Ok(config));
    }
}

#[test]
fn an_unnamed_configuration_prints_its_changes_to_the_nearest_named_one() {
    let edac = Config::DFS_BAB_WDEG_EDAC;
    let seeded = |timing, selection| Config {
        seed: Some(heuristic::Config { timing, selection }),
        ..edac
    };
    let printed = [
        ("pbqp.dfs_bab_wdeg_edac(seed=none)", Config { seed: None, ..edac }),
        (
            "pbqp.dfs_bab_wdeg_edac(seed=pbqp.rn_early_ratio)",
            seeded(Timing::Early, Selection::Ratio),
        ),
        (
            "pbqp.dfs_bab_wdeg_edac(seed=late:ratio)",
            seeded(Timing::Late, Selection::Ratio),
        ),
        (
            "pbqp.dfs_bab_wdeg_edac(seed=early:max_degree)",
            seeded(Timing::Early, Selection::MaxDegree),
        ),
        (
            "pbqp.dfs_bab_wdeg_edac(strategy=luby:7)",
            Config {
                strategy: Strategy::LubyDfs {
                    unit: NonZeroU64::new(7).unwrap(),
                },
                ..edac
            },
        ),
        (
            "pbqp.dfs_bab_wdeg_edac(strategy=dhbfs:3)",
            Config {
                strategy: Strategy::DeterministicHbfs {
                    tasks: NonZeroUsize::new(3).unwrap(),
                },
                ..edac
            },
        ),
        (
            "pbqp.dfs_bab_edac(order=ratio)",
            Config {
                order: Order::Rule(Selection::Ratio),
                ..edac
            },
        ),
        (
            "pbqp.dfs_bab_wdeg(consistency=edac_alt:5)",
            Config {
                consistency: Consistency::Edac {
                    budget: 5,
                    root: RootDac::Alternating,
                },
                ..edac
            },
        ),
        (
            "pbqp.dfs_bab_wdeg_edac(branching=dway)",
            Config {
                branching: Branching::DWay,
                ..edac
            },
        ),
        (
            "pbqp.dfs_bab(rii=root)",
            Config {
                rii: Rii::Root,
                ..Config::DFS_BAB
            },
        ),
        ("pbqp.dfs_bab_wdeg_edac(rm=on)", Config { rm: true, ..edac }),
        (
            "pbqp.dfs_bab(dee=sns)",
            Config {
                dee: Dee::RootSubstitutability,
                ..Config::DFS_BAB
            },
        ),
        (
            "pbqp.dfs_bab_wdeg_edac(vac=depth:3:10)",
            Config {
                vac: Some(Vac {
                    scale: NonZeroU32::new(10).unwrap(),
                    depth: 3,
                }),
                ..edac
            },
        ),
        (
            "pbqp.dfs_bab_wdeg_edac_lap(subst=on)",
            Config {
                lap: true,
                subst: true,
                ..edac
            },
        ),
        (
            "pbqp.dfs_bab_wdeg_edac_be(dds=on)",
            Config {
                bucket_elimination: true,
                dds: true,
                ..edac
            },
        ),
        ("pbqp.dfs_bab_wdeg_edac_sym", Config { symmetry: true, ..edac }),
        (
            "pbqp.dfs_bab_wdeg_edac_lap(sym=on)",
            Config {
                lap: true,
                symmetry: true,
                ..edac
            },
        ),
        (
            "pbqp.dfs_bab_wdeg_edac(ls=tabu:100)",
            Config {
                local_search: Some(LocalSearchSeed {
                    method: Method::Tabu,
                    moves: NonZeroU64::new(100).unwrap(),
                }),
                ..edac
            },
        ),
    ];
    for (text, config) in printed {
        assert_eq!(text.parse(), Ok(config), "{text}");
        let canonical = config.to_string();
        assert_eq!(canonical.parse(), Ok(config), "{canonical}");
        assert_eq!(canonical, text);
    }
}

#[test]
fn several_texts_name_one_configuration() {
    for text in [
        " pbqp.dfs_bab ( consistency = edac:10000 , order = wdeg ) ",
        "pbqp.dfs_bab_wdeg_edac(seed=late:llvm)",
        "pbqp.dfs_bab_wdeg_edac(vac=off)",
    ] {
        assert_eq!(text.parse(), Ok(Config::DFS_BAB_WDEG_EDAC), "{text}");
    }
}

#[test]
fn a_text_that_is_not_one_configuration_is_refused() {
    let unknown_key = |key: &str| ParseConfigError::UnknownKey { key: key.to_owned() };
    let invalid = |key, value: &str| ParseConfigError::InvalidValue {
        key,
        value: value.to_owned(),
    };
    let refused = [
        ("pbqp.dfs_bab, pbqp.dfs_bab_wdeg", ParseConfigError::SeveralWorkers),
        ("pbqp.phbfs_wdeg_edac(threads=1)", unknown_key("threads")),
        ("pbqp.phbfs_wdeg_edac(threads=4)", unknown_key("threads")),
        ("pbqp.dfs_bab(color=red)", unknown_key("color")),
        (
            "share=on; pbqp.dfs_bab",
            ParseConfigError::UnknownId { id: "share".to_owned() },
        ),
        (
            "pbqp.lns",
            ParseConfigError::UnknownId {
                id: "pbqp.lns".to_owned(),
            },
        ),
        ("pbqp.dfs_bab(seed=early)", invalid("seed", "early")),
        ("pbqp.dfs_bab(vac=depth:0:1000)", invalid("vac", "depth:0:1000")),
        (
            "pbqp.dfs_bab(rii=on,rii=off)",
            ParseConfigError::RepeatedKey { key: "rii".to_owned() },
        ),
        (
            "",
            ParseConfigError::Syntax {
                offset: 0,
                expected: "a configuration id",
            },
        ),
        (
            "pbqp.dfs_bab(rii=on",
            ParseConfigError::Syntax {
                offset: 19,
                expected: "',' or ')'",
            },
        ),
        (
            "pbqp.dfs_bab pbqp.dfs_bab",
            ParseConfigError::Syntax {
                offset: 13,
                expected: "the end",
            },
        ),
    ];
    for (text, error) in refused {
        assert_eq!(text.parse::<Config>(), Err(error), "{text}");
    }
}
