//! Taillard's flow-shop and job-shop benchmarks, generated from his published
//! seeds (É. Taillard, "Benchmarks for basic scheduling problems", European
//! Journal of Operational Research 64, 278–285, 1993).
//!
//! [`FLOW_SHOPS`] holds the size and time seed of each of his 120 flow shops,
//! ta001 to ta120, and [`JOB_SHOPS`] the size, time seed and machine seed of
//! each of his 80 job shops, ta01 to ta80, both in his order. Generating an
//! entry gives the instance that his files publish, which the
//! `just crosscheck-taillard` recipe confirms for all 200 by comparing them
//! with the files themselves. The repository holds the seeds, not the files.
//!
//! ```
//! use campion_shop_scheduling::generators::taillard::{FLOW_SHOPS, JOB_SHOPS};
//! use campion_shop_scheduling::{OperationId, Shop};
//!
//! let ta001 = FLOW_SHOPS[0].generate()?;
//! assert_eq!((ta001.shop(), ta001.job_count(), ta001.machine_count()), (Shop::Flow, 20, 5));
//! assert_eq!(ta001.operation(OperationId::new(0)).processing_time, 54);
//!
//! let ta01 = JOB_SHOPS[0].generate()?;
//! assert_eq!((ta01.shop(), ta01.job_count(), ta01.machine_count()), (Shop::Job, 15, 15));
//! # Ok::<(), campion_shop_scheduling::BuildError>(())
//! ```
//!
//! # The generator
//!
//! Taillard draws from the Lehmer generator X ← 16807·X mod (2³¹ − 1), which
//! he computes with Schrage's method to stay within 32-bit integers. A draw
//! U\[low, high\] advances X and returns low + ⌊(X / m)·(high − low + 1)⌋,
//! where m = 2³¹ − 1.
//!
//! - A flow shop draws its processing times U\[1, 99\] machine by machine and,
//!   on each machine, job by job, all from the time seed.
//! - A job shop draws its processing times U\[1, 99\] job by job and, in each
//!   job, operation by operation, from the time seed. Then each job's route
//!   starts as the machines in id order, and for each job, and each position j
//!   of its route in turn, the machine at j swaps with the one at
//!   U\[j, machines − 1\], drawn from the machine seed.
//!
//! The order of the loops and the swap follow the Pascal procedures of the
//! paper, as OR-Library's `flowshop2.txt` and `jobshop2.txt` reproduce them.

use crate::builder::BuildError;
use crate::model::{Instance, MachineId, Shop, Visit};

/// The size and seed of one of Taillard's flow shops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlowShop {
    /// The number of jobs.
    pub jobs: usize,
    /// The number of machines.
    pub machines: usize,
    /// The seed of the processing times.
    pub time_seed: u32,
}

/// The size and seeds of one of Taillard's job shops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JobShop {
    /// The number of jobs.
    pub jobs: usize,
    /// The number of machines.
    pub machines: usize,
    /// The seed of the processing times.
    pub time_seed: u32,
    /// The seed of the routes.
    pub machine_seed: u32,
}

impl FlowShop {
    /// Generates the flow shop, whose jobs visit the machines in id order.
    ///
    /// Returns [`BuildError::NoMachines`] without machines.
    pub fn generate(&self) -> Result<Instance, BuildError> {
        let mut time_stream = Lehmer::new(self.time_seed);
        let time_by_machine: Vec<Vec<i64>> = (0..self.machines)
            .map(|_| (0..self.jobs).map(|_| time_stream.draw_processing_time()).collect())
            .collect();
        let mut builder = Instance::builder(Shop::Flow, self.machines);
        for job in 0..self.jobs {
            let visits: Vec<Visit> = time_by_machine
                .iter()
                .enumerate()
                .map(|(machine, row)| Visit {
                    machine: MachineId::new(machine),
                    processing_time: row[job],
                })
                .collect();
            builder.add_job(&visits)?;
        }
        builder.build()
    }
}

impl JobShop {
    /// Generates the job shop, in which every job visits every machine once.
    ///
    /// Returns [`BuildError::NoMachines`] without machines.
    pub fn generate(&self) -> Result<Instance, BuildError> {
        if self.machines == 0 {
            return Err(BuildError::NoMachines);
        }
        let mut time_stream = Lehmer::new(self.time_seed);
        let time_by_job: Vec<Vec<i64>> = (0..self.jobs)
            .map(|_| (0..self.machines).map(|_| time_stream.draw_processing_time()).collect())
            .collect();
        let mut machine_stream = Lehmer::new(self.machine_seed);
        let mut builder = Instance::builder(Shop::Job, self.machines);
        for job_times in &time_by_job {
            let mut route: Vec<MachineId> = (0..self.machines).map(MachineId::new).collect();
            for position in 0..route.len() {
                let chosen = machine_stream.draw_uniform(position as u64, route.len() as u64 - 1) as usize;
                route.swap(position, chosen);
            }
            let visits: Vec<Visit> = route
                .into_iter()
                .zip(job_times)
                .map(|(machine, &processing_time)| Visit {
                    machine,
                    processing_time,
                })
                .collect();
            builder.add_job(&visits)?;
        }
        builder.build()
    }
}

/// Taillard's random number generator. Its state is what he calls the seed,
/// which each draw replaces.
struct Lehmer {
    seed: u64,
}

impl Lehmer {
    const MULTIPLIER: u64 = 16_807;
    const MODULUS: u64 = (1 << 31) - 1;

    fn new(seed: u32) -> Self {
        Self { seed: u64::from(seed) }
    }

    /// Draws a processing time U[1, 99].
    fn draw_processing_time(&mut self) -> i64 {
        self.draw_uniform(1, 99) as i64
    }

    /// Draws U[low, high], for `low <= high`.
    ///
    /// The new seed X is 16807·X mod m, computed exactly in 64-bit integers.
    /// Schrage's method, which Taillard uses, gives the same value with 32-bit
    /// integers for every seed below m, which holds all of his.
    ///
    /// The draw then takes ⌊X·(high − low + 1) / m⌋ in integers, where
    /// Taillard multiplies the double X / m by the span and truncates. The two
    /// agree for every span below about 2·10⁶. For 0 < X < m, X·span / m is
    /// no integer, since m is prime and divides neither factor, so it lies at
    /// least 1/m ≈ 4.7·10⁻¹⁰ from the nearest integer. The two roundings of
    /// the double computation move it by at most 2⁻⁵² relative, under
    /// 2.3·10⁻¹⁶·span, which is less than 1/m, so truncation gives the same
    /// integer. X = 0 gives 0 both ways.
    fn draw_uniform(&mut self, low: u64, high: u64) -> u64 {
        self.seed = Self::MULTIPLIER * self.seed % Self::MODULUS;
        low + self.seed * (high - low + 1) / Self::MODULUS
    }
}

const fn flow(jobs: usize, machines: usize, time_seed: u32) -> FlowShop {
    FlowShop {
        jobs,
        machines,
        time_seed,
    }
}

const fn job(jobs: usize, machines: usize, time_seed: u32, machine_seed: u32) -> JobShop {
    JobShop {
        jobs,
        machines,
        time_seed,
        machine_seed,
    }
}

/// Taillard's 120 flow shops: ta001 is `FLOW_SHOPS[0]` and ta120
/// `FLOW_SHOPS[119]`.
pub const FLOW_SHOPS: [FlowShop; 120] = [
    flow(20, 5, 873654221),    // ta001
    flow(20, 5, 379008056),    // ta002
    flow(20, 5, 1866992158),   // ta003
    flow(20, 5, 216771124),    // ta004
    flow(20, 5, 495070989),    // ta005
    flow(20, 5, 402959317),    // ta006
    flow(20, 5, 1369363414),   // ta007
    flow(20, 5, 2021925980),   // ta008
    flow(20, 5, 573109518),    // ta009
    flow(20, 5, 88325120),     // ta010
    flow(20, 10, 587595453),   // ta011
    flow(20, 10, 1401007982),  // ta012
    flow(20, 10, 873136276),   // ta013
    flow(20, 10, 268827376),   // ta014
    flow(20, 10, 1634173168),  // ta015
    flow(20, 10, 691823909),   // ta016
    flow(20, 10, 73807235),    // ta017
    flow(20, 10, 1273398721),  // ta018
    flow(20, 10, 2065119309),  // ta019
    flow(20, 10, 1672900551),  // ta020
    flow(20, 20, 479340445),   // ta021
    flow(20, 20, 268827376),   // ta022
    flow(20, 20, 1958948863),  // ta023
    flow(20, 20, 918272953),   // ta024
    flow(20, 20, 555010963),   // ta025
    flow(20, 20, 2010851491),  // ta026
    flow(20, 20, 1519833303),  // ta027
    flow(20, 20, 1748670931),  // ta028
    flow(20, 20, 1923497586),  // ta029
    flow(20, 20, 1829909967),  // ta030
    flow(50, 5, 1328042058),   // ta031
    flow(50, 5, 200382020),    // ta032
    flow(50, 5, 496319842),    // ta033
    flow(50, 5, 1203030903),   // ta034
    flow(50, 5, 1730708564),   // ta035
    flow(50, 5, 450926852),    // ta036
    flow(50, 5, 1303135678),   // ta037
    flow(50, 5, 1273398721),   // ta038
    flow(50, 5, 587288402),    // ta039
    flow(50, 5, 248421594),    // ta040
    flow(50, 10, 1958948863),  // ta041
    flow(50, 10, 575633267),   // ta042
    flow(50, 10, 655816003),   // ta043
    flow(50, 10, 1977864101),  // ta044
    flow(50, 10, 93805469),    // ta045
    flow(50, 10, 1803345551),  // ta046
    flow(50, 10, 49612559),    // ta047
    flow(50, 10, 1899802599),  // ta048
    flow(50, 10, 2013025619),  // ta049
    flow(50, 10, 578962478),   // ta050
    flow(50, 20, 1539989115),  // ta051
    flow(50, 20, 691823909),   // ta052
    flow(50, 20, 655816003),   // ta053
    flow(50, 20, 1315102446),  // ta054
    flow(50, 20, 1949668355),  // ta055
    flow(50, 20, 1923497586),  // ta056
    flow(50, 20, 1805594913),  // ta057
    flow(50, 20, 1861070898),  // ta058
    flow(50, 20, 715643788),   // ta059
    flow(50, 20, 464843328),   // ta060
    flow(100, 5, 896678084),   // ta061
    flow(100, 5, 1179439976),  // ta062
    flow(100, 5, 1122278347),  // ta063
    flow(100, 5, 416756875),   // ta064
    flow(100, 5, 267829958),   // ta065
    flow(100, 5, 1835213917),  // ta066
    flow(100, 5, 1328833962),  // ta067
    flow(100, 5, 1418570761),  // ta068
    flow(100, 5, 161033112),   // ta069
    flow(100, 5, 304212574),   // ta070
    flow(100, 10, 1539989115), // ta071
    flow(100, 10, 655816003),  // ta072
    flow(100, 10, 960914243),  // ta073
    flow(100, 10, 1915696806), // ta074
    flow(100, 10, 2013025619), // ta075
    flow(100, 10, 1168140026), // ta076
    flow(100, 10, 1923497586), // ta077
    flow(100, 10, 167698528),  // ta078
    flow(100, 10, 1528387973), // ta079
    flow(100, 10, 993794175),  // ta080
    flow(100, 20, 450926852),  // ta081
    flow(100, 20, 1462772409), // ta082
    flow(100, 20, 1021685265), // ta083
    flow(100, 20, 83696007),   // ta084
    flow(100, 20, 508154254),  // ta085
    flow(100, 20, 1861070898), // ta086
    flow(100, 20, 26482542),   // ta087
    flow(100, 20, 444956424),  // ta088
    flow(100, 20, 2115448041), // ta089
    flow(100, 20, 118254244),  // ta090
    flow(200, 10, 471503978),  // ta091
    flow(200, 10, 1215892992), // ta092
    flow(200, 10, 135346136),  // ta093
    flow(200, 10, 1602504050), // ta094
    flow(200, 10, 160037322),  // ta095
    flow(200, 10, 551454346),  // ta096
    flow(200, 10, 519485142),  // ta097
    flow(200, 10, 383947510),  // ta098
    flow(200, 10, 1968171878), // ta099
    flow(200, 10, 540872513),  // ta100
    flow(200, 20, 2013025619), // ta101
    flow(200, 20, 475051709),  // ta102
    flow(200, 20, 914834335),  // ta103
    flow(200, 20, 810642687),  // ta104
    flow(200, 20, 1019331795), // ta105
    flow(200, 20, 2056065863), // ta106
    flow(200, 20, 1342855162), // ta107
    flow(200, 20, 1325809384), // ta108
    flow(200, 20, 1988803007), // ta109
    flow(200, 20, 765656702),  // ta110
    flow(500, 20, 1368624604), // ta111
    flow(500, 20, 450181436),  // ta112
    flow(500, 20, 1927888393), // ta113
    flow(500, 20, 1759567256), // ta114
    flow(500, 20, 606425239),  // ta115
    flow(500, 20, 19268348),   // ta116
    flow(500, 20, 1298201670), // ta117
    flow(500, 20, 2041736264), // ta118
    flow(500, 20, 379756761),  // ta119
    flow(500, 20, 28837162),   // ta120
];

/// Taillard's 80 job shops: ta01 is `JOB_SHOPS[0]` and ta80 `JOB_SHOPS[79]`.
pub const JOB_SHOPS: [JobShop; 80] = [
    job(15, 15, 840612802, 398197754),    // ta01
    job(15, 15, 1314640371, 386720536),   // ta02
    job(15, 15, 1227221349, 316176388),   // ta03
    job(15, 15, 342269428, 1806358582),   // ta04
    job(15, 15, 1603221416, 1501949241),  // ta05
    job(15, 15, 1357584978, 1734077082),  // ta06
    job(15, 15, 44531661, 1374316395),    // ta07
    job(15, 15, 302545136, 2092186050),   // ta08
    job(15, 15, 1153780144, 1393392374),  // ta09
    job(15, 15, 73896786, 1544979948),    // ta10
    job(20, 15, 533484900, 317419073),    // ta11
    job(20, 15, 1894307698, 1474268163),  // ta12
    job(20, 15, 874340513, 509669280),    // ta13
    job(20, 15, 1124986343, 1209573668),  // ta14
    job(20, 15, 1463788335, 529048107),   // ta15
    job(20, 15, 1056908795, 25321885),    // ta16
    job(20, 15, 195672285, 1717580117),   // ta17
    job(20, 15, 961965583, 1353003786),   // ta18
    job(20, 15, 1610169733, 1734469503),  // ta19
    job(20, 15, 532794656, 998486810),    // ta20
    job(20, 20, 1035939303, 773961798),   // ta21
    job(20, 20, 5997802, 1872541150),     // ta22
    job(20, 20, 1357503601, 722225039),   // ta23
    job(20, 20, 806159563, 1166962073),   // ta24
    job(20, 20, 1902815253, 1879990068),  // ta25
    job(20, 20, 1503184031, 1850351876),  // ta26
    job(20, 20, 1032645967, 99711329),    // ta27
    job(20, 20, 229894219, 1158117804),   // ta28
    job(20, 20, 823349822, 108033225),    // ta29
    job(20, 20, 1297900341, 489486403),   // ta30
    job(30, 15, 98640593, 1981283465),    // ta31
    job(30, 15, 1839268120, 248890888),   // ta32
    job(30, 15, 573875290, 2081512253),   // ta33
    job(30, 15, 1670898570, 788294565),   // ta34
    job(30, 15, 1118914567, 1074349202),  // ta35
    job(30, 15, 178750207, 294279708),    // ta36
    job(30, 15, 1549372605, 596993084),   // ta37
    job(30, 15, 798174738, 151685779),    // ta38
    job(30, 15, 553410952, 1329272528),   // ta39
    job(30, 15, 1661531649, 1173386294),  // ta40
    job(30, 20, 1841414609, 1357882888),  // ta41
    job(30, 20, 2116959593, 1546338557),  // ta42
    job(30, 20, 796392706, 1230864158),   // ta43
    job(30, 20, 532496463, 254174057),    // ta44
    job(30, 20, 2020525633, 978943053),   // ta45
    job(30, 20, 524444252, 185526083),    // ta46
    job(30, 20, 1569394691, 487269855),   // ta47
    job(30, 20, 1460267840, 1631446539),  // ta48
    job(30, 20, 198324822, 1937476577),   // ta49
    job(30, 20, 38071822, 1541985579),    // ta50
    job(50, 15, 17271, 718939),           // ta51
    job(50, 15, 660481279, 449650254),    // ta52
    job(50, 15, 352229765, 949737911),    // ta53
    job(50, 15, 1197518780, 166840558),   // ta54
    job(50, 15, 1376020303, 483922052),   // ta55
    job(50, 15, 2106639239, 955932362),   // ta56
    job(50, 15, 1765352082, 1209982549),  // ta57
    job(50, 15, 1105092880, 1349003108),  // ta58
    job(50, 15, 907248070, 919544535),    // ta59
    job(50, 15, 2011630757, 1845447001),  // ta60
    job(50, 20, 8493988, 2738939),        // ta61
    job(50, 20, 1991925010, 709517751),   // ta62
    job(50, 20, 342093237, 786960785),    // ta63
    job(50, 20, 1634043183, 973178279),   // ta64
    job(50, 20, 341706507, 286513148),    // ta65
    job(50, 20, 320167954, 1411193018),   // ta66
    job(50, 20, 1089696753, 298068750),   // ta67
    job(50, 20, 433032965, 1589656152),   // ta68
    job(50, 20, 615974477, 331205412),    // ta69
    job(50, 20, 236150141, 592292984),    // ta70
    job(100, 20, 302034063, 1203569070),  // ta71
    job(100, 20, 1437643198, 1692025209), // ta72
    job(100, 20, 1792475497, 1039908559), // ta73
    job(100, 20, 1647273132, 1012841433), // ta74
    job(100, 20, 696480901, 1689682358),  // ta75
    job(100, 20, 1785569423, 1092647459), // ta76
    job(100, 20, 117806902, 739059626),   // ta77
    job(100, 20, 1639154709, 1319962509), // ta78
    job(100, 20, 2007423389, 749368241),  // ta79
    job(100, 20, 682761130, 262763021),   // ta80
];
