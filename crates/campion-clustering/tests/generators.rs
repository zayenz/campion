//! The seeded point and dissimilarity generators: repeatable output and refused
//! parameters.

use campion_clustering::PointsError;
use campion_clustering::generators::{
    GaussianMixture, GeneratorError, LineClusters, gaussian_mixture, line_clusters, noisy_gaussian_mixture,
    random_dissimilarity, uniform_points,
};

const MIXTURE: GaussianMixture = GaussianMixture {
    points: 30,
    dimension: 3,
    clusters: 4,
    centre_range: 50.0,
    deviation: 2.0,
    seed: 11,
};

const LINE: LineClusters = LineClusters {
    points: 40,
    clusters: 3,
    spacing: 100,
    spread: 2,
    offset: 1e6,
    seed: 11,
};

#[test]
fn the_same_seed_gives_the_same_points() {
    assert_eq!(gaussian_mixture::<f64>(&MIXTURE), gaussian_mixture::<f64>(&MIXTURE));
    assert_eq!(gaussian_mixture::<f32>(&MIXTURE), gaussian_mixture::<f32>(&MIXTURE));
    let other_seed = GaussianMixture { seed: 12, ..MIXTURE };
    assert_ne!(gaussian_mixture::<f64>(&MIXTURE), gaussian_mixture::<f64>(&other_seed));
    assert_eq!(
        uniform_points::<f64>(5, 2, -1.0..1.0, 3),
        uniform_points::<f64>(5, 2, -1.0..1.0, 3)
    );
    assert_eq!(line_clusters::<f64>(&LINE), line_clusters::<f64>(&LINE));
    assert_eq!(random_dissimilarity(12, 50, 3), random_dissimilarity(12, 50, 3));
    assert_ne!(random_dissimilarity(12, 50, 3), random_dissimilarity(12, 50, 4));
}

#[test]
fn generated_points_have_their_shape_and_bounds() {
    let mixture = gaussian_mixture::<f32>(&MIXTURE).unwrap();
    assert_eq!(mixture.view().point_count(), 30);
    assert_eq!(mixture.view().dimension(), 3);

    let uniform = uniform_points::<f64>(50, 2, -1.0..1.0, 3).unwrap();
    assert!(
        uniform
            .view()
            .coordinates()
            .iter()
            .all(|value| (-1.0..1.0).contains(value))
    );

    // The noise follows the mixture's points and lies in the box of the centres.
    let noisy = noisy_gaussian_mixture::<f64>(&MIXTURE, 20).unwrap();
    assert_eq!(noisy.view().point_count(), 50);
    let mixture_coordinates = gaussian_mixture::<f64>(&MIXTURE).unwrap().view().coordinates().to_vec();
    let (clustered, noise) = noisy.view().coordinates().split_at(30 * 3);
    assert_eq!(clustered, mixture_coordinates);
    assert!(noise.iter().all(|value| (-50.0..50.0).contains(value)));
    assert_eq!(noisy_gaussian_mixture::<f64>(&MIXTURE, 0), gaussian_mixture(&MIXTURE));

    let line = line_clusters::<f64>(&LINE).unwrap();
    for (point, &value) in line.view().coordinates().iter().enumerate() {
        let centre = 1e6 + (point % 3) as f64 * 100.0;
        assert!((value - centre).abs() <= 2.0);
        assert_eq!(value.fract(), 0.0);
    }

    let matrix = random_dissimilarity(12, 3, 7).unwrap();
    assert_eq!(matrix.object_count(), 12);
    assert!(!matrix.is_metric());
    let entries: Vec<i64> = (0..12)
        .flat_map(|first| (first + 1..12).map(move |second| (first, second)))
        .map(|(first, second)| matrix.dissimilarity(first, second))
        .collect();
    assert!(entries.iter().all(|entry| (0..=3).contains(entry)));
    assert!((0..=3).all(|value| entries.contains(&value)));
}

#[test]
fn invalid_parameters_are_refused() {
    let invalid = |parameter| Err(GeneratorError::InvalidParameter { parameter });
    let no_clusters = GaussianMixture { clusters: 0, ..MIXTURE };
    assert_eq!(gaussian_mixture::<f64>(&no_clusters), invalid("clusters"));
    let negative = GaussianMixture {
        deviation: -1.0,
        ..MIXTURE
    };
    assert_eq!(gaussian_mixture::<f64>(&negative), invalid("deviation"));
    let infinite = GaussianMixture {
        centre_range: f64::INFINITY,
        ..MIXTURE
    };
    assert_eq!(gaussian_mixture::<f64>(&infinite), invalid("centre_range"));
    assert_eq!(uniform_points::<f64>(5, 2, 1.0..-1.0, 3), invalid("bounds"));
    assert_eq!(uniform_points::<f64>(5, 2, 0.0..f64::NAN, 3), invalid("bounds"));
    let no_line_clusters = LineClusters { clusters: 0, ..LINE };
    assert_eq!(line_clusters::<f64>(&no_line_clusters), invalid("clusters"));
    let nan_offset = LineClusters {
        offset: f64::NAN,
        ..LINE
    };
    assert_eq!(line_clusters::<f64>(&nan_offset), invalid("offset"));
    let invalid_matrix = |parameter| Err(GeneratorError::InvalidParameter { parameter });
    assert_eq!(random_dissimilarity(0, 5, 1), invalid_matrix("objects"));
    assert_eq!(random_dissimilarity(3, -1, 1), invalid_matrix("max_dissimilarity"));
    assert_eq!(
        random_dissimilarity(3, i64::MAX, 1),
        invalid_matrix("max_dissimilarity")
    );
    assert_eq!(
        uniform_points::<f64>(0, 2, -1.0..1.0, 3),
        Err(GeneratorError::Points(PointsError::NoPoints))
    );
    let huge = GaussianMixture {
        centre_range: 1e300,
        ..MIXTURE
    };
    assert!(matches!(
        gaussian_mixture::<f32>(&huge),
        Err(GeneratorError::Points(PointsError::NonFiniteCoordinate { .. }))
    ));
}
