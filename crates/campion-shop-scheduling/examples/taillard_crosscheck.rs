//! Compares Taillard's published flow-shop and job-shop files with the
//! instances that `generators::taillard` generates from his seeds.
//!
//! `just crosscheck-taillard` fetches the files and passes them in his order:
//! the flow-shop files from ta001 to ta120, then the job-shop files from ta01
//! to ta80. The program reads every instance, takes the flow shops and the job
//! shops each in file order, and requires them to equal `FLOW_SHOPS` and
//! `JOB_SHOPS` one by one. It exits with status 1 on any difference.

use std::env;
use std::fs;
use std::process::ExitCode;

use campion_shop_scheduling::formats::taillard;
use campion_shop_scheduling::generators::taillard::{FLOW_SHOPS, JOB_SHOPS};
use campion_shop_scheduling::{BuildError, Instance, Shop};

fn main() -> ExitCode {
    let paths: Vec<String> = env::args().skip(1).collect();
    let (published_flow_shops, published_job_shops) = match read_published(&paths) {
        Ok(published) => published,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let flow_shops_agree = compare(
        "flow",
        3,
        &published_flow_shops,
        FLOW_SHOPS.iter().map(|shop| shop.generate()),
    );
    let job_shops_agree = compare(
        "job",
        2,
        &published_job_shops,
        JOB_SHOPS.iter().map(|shop| shop.generate()),
    );
    if flow_shops_agree && job_shops_agree {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Reads every instance of the files at `paths` and returns the flow shops and the job
/// shops, each in file order, or the first file that cannot be read.
fn read_published(paths: &[String]) -> Result<(Vec<Instance>, Vec<Instance>), String> {
    let mut flow_shops = Vec::new();
    let mut job_shops = Vec::new();
    for path in paths {
        let bytes = fs::read(path).map_err(|error| format!("{path}: {error}"))?;
        let instances = taillard::read_all(&bytes).map_err(|error| format!("{path}: {error}"))?;
        for instance in instances {
            match instance.shop() {
                Shop::Flow => flow_shops.push(instance),
                Shop::Job => job_shops.push(instance),
                Shop::Open => unreachable!("Taillard's layout has no open shops"),
            }
        }
    }
    Ok((flow_shops, job_shops))
}

/// Compares the published instances of one shop type with the generated ones,
/// prints each difference and a summary, and returns whether all of them are
/// equal. `digits` is the width of Taillard's instance numbers for the type.
fn compare(
    shop: &str,
    digits: usize,
    published: &[Instance],
    generated: impl ExactSizeIterator<Item = Result<Instance, BuildError>>,
) -> bool {
    let expected = generated.len();
    let mut equal = 0;
    for (index, (published, generated)) in published.iter().zip(generated).enumerate() {
        let name = format!("ta{:0digits$}", index + 1);
        match generated {
            Ok(generated) if generated == *published => equal += 1,
            Ok(_) => eprintln!("{name}: the generated {shop} shop differs from the published one"),
            Err(error) => eprintln!("{name}: the {shop} shop cannot be generated: {error}"),
        }
    }
    println!(
        "{equal} of {expected} generated {shop} shops equal the published ones ({} published)",
        published.len()
    );
    equal == expected && published.len() == expected
}
