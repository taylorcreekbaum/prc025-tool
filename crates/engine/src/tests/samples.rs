//! A project that uses every structure of the model and an evaluation that
//! holds every type and every variant of the result contract. The values are
//! plausible but they are test data, not a worked example.

use crate::catalog::{DiagnosticCode, NotSupportedCode, StatusCode};
use crate::model::*;
use crate::result::*;

fn s(text: &str) -> String {
    text.to_string()
}

fn node(id: &str, name: &str, x: f64, y: f64, component: Component) -> Node {
    Node {
        id: s(id),
        name: s(name),
        x,
        y,
        rotation: 0,
        size: None,
        notes: String::new(),
        component,
    }
}

fn power(id: &str, from: (&str, &str), to: (&str, &str)) -> Edge {
    edge(id, EdgeKind::Power, from, to)
}

fn signal(id: &str, from: (&str, &str), to: (&str, &str)) -> Edge {
    edge(id, EdgeKind::Signal, from, to)
}

fn edge(id: &str, kind: EdgeKind, from: (&str, &str), to: (&str, &str)) -> Edge {
    Edge {
        id: s(id),
        kind,
        from: PortRef {
            node: s(from.0),
            port: s(from.1),
        },
        to: PortRef {
            node: s(to.0),
            port: s(to.1),
        },
        waypoints: Vec::new(),
    }
}

fn element(id: &str, label: &str, function: ElementFunction) -> ProtectionElement {
    ProtectionElement {
        id: s(id),
        label: s(label),
        enabled: true,
        setting_group: s("1"),
        function,
        current_inputs: Vec::new(),
        voltage_input: None,
        direction: Direction::NonDirectional,
        exclusion: None,
        element_override: None,
        simulations: Vec::new(),
        pickup_tolerance: None,
        time_tolerance: None,
        delta_ct_conversion: None,
        notes: String::new(),
    }
}

/// An override of the given kind with its four texts and nothing else.
fn determination(kind: OverrideKind, reason: &str, reference: &str) -> ElementOverride {
    ElementOverride {
        kind,
        application: None,
        option: None,
        units_behind: None,
        load: None,
        voltage_kv: None,
        statement_type: None,
        reason: s(reason),
        reference: s(reference),
        by: s("A. Reviewer"),
        date: s("2026-01-15"),
    }
}

fn simulation(location: SimulationLocation, configuration_id: Option<&str>) -> SimulationResult {
    SimulationResult {
        max_mvar: Some(1250.0),
        coincident_kv: Some(21.3),
        location: Some(location),
        initial_mw: Some(700.0),
        depressed_voltage_at: Some(DepressedVoltageLocation::GsuHighSide),
        reference: s("Dynamic study DS-12"),
        date: s("2025-11-03"),
        case: s("Summer peak, both units"),
        configuration_id: configuration_id.map(s),
    }
}

fn curve(family: CurveFamily) -> TimeCurve {
    TimeCurve {
        family,
        time_dial: Some(4.0),
        ..TimeCurve::default()
    }
}

fn ratio_basis(source: RatioSource, reference: &str) -> RatioBasis {
    RatioBasis {
        source,
        reference: s(reference),
    }
}

/// A project that uses every input structure.
pub fn full_project() -> Project {
    let gsu = Transformer2W {
        role: Some(TransformerRole::Gsu),
        max_mva: Some(903.0),
        hv_kv: Some(346.5),
        lv_kv: Some(22.0),
        detc: Some(DetcEntry::Fitted(Detc {
            winding: WindingPort::Hv,
            in_service_kv: Some(346.5),
            position_label: s("3"),
            evidence_reference: s("Tap inspection WO-4411"),
            evidence_date: s("2025-04-02"),
        })),
        ltc: None,
        impedance: ImpedanceData {
            base_mva: Some(903.0),
            entry: ImpedanceEntry::ZOnly {
                z_percent: Some(12.14),
                resistance: Some(ResistanceAssumption::TypicalXOverR {
                    cooling_class: Some(CoolingClass::Ofaf),
                }),
            },
        },
        vector_group: s("YNd1"),
        uat_measurement: None,
        associated_units: Vec::new(),
    };
    let collector = Transformer2W {
        role: Some(TransformerRole::Collector),
        max_mva: Some(2.75),
        hv_kv: Some(34.5),
        lv_kv: Some(0.6),
        detc: Some(DetcEntry::NotFitted),
        ltc: Some(Ltc {
            winding: WindingPort::Lv,
            min_kv: Some(0.57),
            max_kv: Some(0.63),
        }),
        impedance: ImpedanceData {
            base_mva: Some(2.75),
            entry: ImpedanceEntry::RAndX {
                r_percent: Some(0.9),
                x_percent: Some(5.7),
            },
        },
        vector_group: s("Dyn1"),
        uat_measurement: None,
        associated_units: Vec::new(),
    };
    let tie = Transformer2W {
        role: Some(TransformerRole::Interconnection),
        max_mva: Some(1000.0),
        hv_kv: Some(500.0),
        lv_kv: Some(345.0),
        detc: Some(DetcEntry::NotFitted),
        ltc: None,
        impedance: ImpedanceData {
            base_mva: Some(600.0),
            entry: ImpedanceEntry::ZAndXOverR {
                z_percent: Some(9.0),
                x_over_r: Some(45.0),
            },
        },
        vector_group: String::new(),
        uat_measurement: None,
        associated_units: Vec::new(),
    };
    let uat = Transformer2W {
        role: Some(TransformerRole::Uat),
        max_mva: Some(60.0),
        hv_kv: Some(22.0),
        lv_kv: Some(4.16),
        detc: None,
        ltc: None,
        impedance: ImpedanceData {
            base_mva: Some(45.0),
            entry: ImpedanceEntry::ZOnly {
                z_percent: Some(7.5),
                resistance: Some(ResistanceAssumption::PureReactance),
            },
        },
        vector_group: String::new(),
        uat_measurement: Some(UatMeasurement {
            current_a: Some(1100.0),
            bus_kv: Some(21.8),
            generator_mw: Some(702.0),
            reference: s("Historian tag UAT1.IA"),
            date: s("2025-07-21"),
        }),
        associated_units: vec![s("g1")],
    };
    let station_service = Transformer2W {
        role: Some(TransformerRole::Other),
        ..Transformer2W::default()
    };
    let three_winding = Transformer3W {
        role: Some(TransformerRole::Gsu),
        w1: Winding {
            rated_kv: Some(138.0),
            max_mva: Some(120.0),
        },
        w2: Winding {
            rated_kv: Some(34.5),
            max_mva: Some(60.0),
        },
        w3: Winding {
            rated_kv: Some(34.5),
            max_mva: Some(60.0),
        },
        z12: ImpedanceData {
            base_mva: Some(60.0),
            entry: ImpedanceEntry::ZAndXOverR {
                z_percent: Some(9.5),
                x_over_r: Some(28.0),
            },
        },
        z13: ImpedanceData {
            base_mva: Some(60.0),
            entry: ImpedanceEntry::ZOnly {
                z_percent: Some(9.6),
                resistance: Some(ResistanceAssumption::TypicalXOverR {
                    cooling_class: Some(CoolingClass::Onaf),
                }),
            },
        },
        z23: ImpedanceData {
            base_mva: Some(60.0),
            entry: ImpedanceEntry::ZOnly {
                z_percent: Some(18.0),
                resistance: Some(ResistanceAssumption::TypicalXOverR {
                    cooling_class: Some(CoolingClass::Onan),
                }),
            },
        },
        detc: Some(DetcEntry::Fitted(Detc {
            winding: WindingPort::W1,
            in_service_kv: Some(141.45),
            position_label: s("2"),
            evidence_reference: String::new(),
            evidence_date: String::new(),
        })),
        ltc: Some(Ltc {
            winding: WindingPort::W2,
            min_kv: Some(31.05),
            max_kv: Some(37.95),
        }),
        vector_group: s("YNd1d1"),
        uat_measurement: None,
        associated_units: Vec::new(),
    };

    let relay = Relay {
        manufacturer: s("SEL"),
        model: s("SEL-787"),
        preset: s("sel"),
        responsible_entity: s("Generator Owner"),
        settings_reference: s("SS-87T rev 4"),
        settings_file: s("87T_2025-05-01.rdb"),
        settings_revision: s("4"),
        settings_date: s("2025-05-01"),
        inputs: vec![
            RelayInput {
                id: s("w1"),
                label: s("IW1"),
                config: InputConfig::Current(CurrentInputConfig {
                    ct_primary_a: Some(2000.0),
                    ct_secondary_a: Some(5.0),
                    ct_connection: Some(CtConnection::Wye),
                    rated_current_a: Some(5.0),
                    nominal_current_a: None,
                }),
            },
            RelayInput {
                id: s("w2"),
                label: s("IW2"),
                config: InputConfig::Current(CurrentInputConfig {
                    ct_primary_a: Some(5000.0),
                    ct_secondary_a: Some(1.0),
                    ct_connection: None,
                    rated_current_a: Some(5.0),
                    nominal_current_a: Some(4.74),
                }),
            },
            RelayInput {
                id: s("v"),
                label: s("VY"),
                config: InputConfig::Voltage(VoltageInputConfig {
                    vt_ratio: Some(200.0),
                    vt_connection: Some(VtConnection::Wye),
                    nominal_voltage: Some(22.0),
                    nominal_voltage_form: NominalVoltageForm::PrimaryKv,
                    nominal_voltage_basis: Some(VoltageBasisKind::LineToLine),
                }),
            },
        ],
        base_mva: Some(903.0),
        base_kv: Some(22.0),
        base_current_a: Some(23698.0),
        elements: relay_elements(),
    };

    let trip_unit = TripUnit {
        manufacturer: s("ABB"),
        model: s("Ekip Touch"),
        settings_reference: s("TU-PV1"),
        settings_date: s("2025-02-11"),
        sensor_a: Some(3200.0),
        plug_a: Some(3200.0),
        long_time_pickup_a: Some(2560.0),
        non_adjustable: false,
        elements: vec![
            ProtectionElement {
                pickup_tolerance: Some(PickupTolerance::Band {
                    no_trip_multiple: Some(1.05),
                    must_trip_multiple: Some(1.2),
                    curve_multiples_of: Some(CurveMultiplesOf::Setting),
                }),
                time_tolerance: Some(TimeTolerance {
                    minus_percent: Some(10.0),
                    minus_seconds: Some(0.02),
                }),
                ..element(
                    "tuL",
                    "L",
                    ElementFunction::Overcurrent(OvercurrentSettings {
                        kind: OvercurrentKind::TripUnitLongTime,
                        pickup: Some(0.8),
                        unit: CurrentUnit::MultipleOfPlug,
                        curve: Some(TimeCurve {
                            family: CurveFamily::I2t,
                            definite_time_s: Some(12.0),
                            reference_multiple: Some(6.0),
                            ..TimeCurve::default()
                        }),
                    }),
                )
            },
            element(
                "tuS",
                "S",
                ElementFunction::Overcurrent(OvercurrentSettings {
                    kind: OvercurrentKind::TripUnitShortTime,
                    pickup: Some(2.0),
                    unit: CurrentUnit::MultipleOfLongTimePickup,
                    curve: Some(TimeCurve {
                        definite_time_s: Some(0.2),
                        ..TimeCurve::default()
                    }),
                }),
            ),
            element(
                "tuI",
                "I",
                ElementFunction::Overcurrent(OvercurrentSettings {
                    kind: OvercurrentKind::TripUnitInstantaneous,
                    pickup: Some(6.0),
                    unit: CurrentUnit::MultipleOfSensor,
                    curve: None,
                }),
            ),
        ],
    };

    let mut hv_bus = node(
        "hvbus",
        "345 kV",
        0.0,
        80.0,
        Component::Bus(Bus {
            nominal_kv: Some(345.0),
            style: BusStyle::Bar,
        }),
    );
    hv_bus.size = Some(240.0);
    let mut junction = node(
        "j1",
        "",
        80.0,
        200.0,
        Component::Bus(Bus {
            nominal_kv: Some(22.0),
            style: BusStyle::Dot,
        }),
    );
    junction.rotation = 90;
    junction.notes = s("Isolated phase bus tap");

    let mut wire = power("p1", ("grid", "t"), ("tie", "hv"));
    wire.waypoints = vec![
        DiagramPoint { x: 0.0, y: 20.0 },
        DiagramPoint { x: 40.0, y: 20.0 },
    ];

    let mut project = Project {
        schema_version: SCHEMA_VERSION,
        saved_by: Some(SavedBy {
            application: s("PRC-025 Loadability Studio"),
            version: s("0.1.0"),
        }),
        info: ProjectInfo {
            facility_name: s("Sample Generating Station"),
            entity_name: s("Sample Power LLC"),
            ncr_id: s("NCR00000"),
            functions: vec![
                FunctionalEntity::GeneratorOwner,
                FunctionalEntity::TransmissionOwner,
            ],
            region: s("SERC"),
            transmission_planner: s("Sample TP"),
            capability_reference: s("MOD-025 submission 2025"),
            document_number: s("PRC025-001"),
            revision: s("B"),
            study_date: s("2026-01-15"),
            prepared_by: Signatory {
                name: s("A. Reviewer"),
                title: s("Protection Engineer"),
                date: s("2026-01-15"),
            },
            reviewed_by: Signatory {
                name: s("B. Reviewer"),
                title: s("Senior Engineer"),
                date: s("2026-01-20"),
            },
            approved_by: Signatory::default(),
            revision_history: vec![RevisionEntry {
                revision: s("A"),
                date: s("2025-06-01"),
                description: s("First issue"),
                by: s("A. Reviewer"),
            }],
            notes: s("Sample data."),
        },
        // Three choices entered, one of them with the option that is also
        // the default of the catalogue; the fourth is not entered.
        study: StudySettings {
            restraint_evaluation: Some(RestraintEvaluation::AtCalculatedVoltage),
            capability_sum: Some(CapabilitySum::VectorAtRatedPowerFactor),
            reactive_with_synchronous: Some(ReactiveWithSynchronous::AddAt130Percent),
            parallel_export_paths: None,
        },
        // G2 runs only with G1: one group with the states "Simple cycle
        // G1", "1x1" and "G1 + G2 out of service"; PV1 is the group of the
        // asynchronous resources ("PV1", "PV1 out of service"). The user
        // de-selected one state and entered the Real Power of G1 for
        // another.
        operating_configurations: OperatingConfigurations {
            dependences: vec![UnitDependence {
                unit: s("g2"),
                runs_only_with: vec![s("g1")],
            }],
            changes: vec![
                ConfigurationChange {
                    in_service: vec![s("g1")],
                    out_of_service: vec![s("g2")],
                    real_power: vec![UnitRealPower {
                        unit: s("g1"),
                        mw: 650.0,
                        reference: s("Capability report CR-7, table 4: G1 in simple cycle"),
                    }],
                    ..ConfigurationChange::default()
                },
                ConfigurationChange {
                    in_service: Vec::new(),
                    out_of_service: vec![s("g1"), s("g2")],
                    evaluated: false,
                    reason: s("PV1 does not export while the combined cycle is out of service."),
                    real_power: Vec::new(),
                },
            ],
        },
        assumptions: vec![
            UserAssumption {
                id: s("ua-1"),
                title: s("Station service transformer"),
                statement: s(
                    "SST supplies building services only and is not needed to keep G1 online.",
                ),
                applies_to: vec![s("sst"), s("e51u")],
                reference: s("One-line E-001, sheet 3"),
                by: s("A. Reviewer"),
                date: s("2026-01-15"),
            },
            UserAssumption {
                id: s("ua-2"),
                statement: s("The capabilities are those of the 2025 submission."),
                by: s("A. Reviewer"),
                date: s("2026-01-15"),
                ..UserAssumption::default()
            },
        ],
        basis_notes: vec![BasisNote {
            entry: s("choice:capability-sum"),
            text: s("The inverter manufacturer confirms that the units share one power factor."),
            written_for: s("vectorAtRatedPowerFactor"),
            by: s("B. Reviewer"),
            date: s("2026-01-20"),
        }],
        nodes: vec![
            node(
                "grid",
                "GRID",
                0.0,
                0.0,
                Component::Grid(Grid {
                    nominal_kv: Some(500.0),
                }),
            ),
            node("tie", "T0", 0.0, 40.0, Component::Transformer2W(tie)),
            hv_bus,
            node(
                "line",
                "L1",
                0.0,
                120.0,
                Component::Line(Line {
                    nominal_kv: Some(345.0),
                    length: s("12.4 mi"),
                }),
            ),
            node("gsu", "T1", 0.0, 160.0, Component::Transformer2W(gsu)),
            junction,
            node(
                "g1",
                "G1",
                0.0,
                280.0,
                Component::SyncGenerator(SyncGenerator {
                    nameplate_mva: Some(903.0),
                    rated_pf: Some(0.85),
                    rated_kv: Some(22.0),
                    gross_mw_reported: Some(700.0),
                    elected_mw: Some(710.0),
                    capability_reference: s("MOD-025 test report 2024"),
                    capability_date: s("2024-08-14"),
                    field_forcing: Some(simulation(SimulationLocation::GeneratorBus, None)),
                }),
            ),
            node(
                "g2",
                "G2",
                40.0,
                280.0,
                Component::SyncGenerator(SyncGenerator {
                    nameplate_mva: Some(250.0),
                    rated_pf: Some(0.9),
                    rated_kv: Some(22.0),
                    gross_mw_reported: Some(225.0),
                    elected_mw: None,
                    capability_reference: s("MOD-025 test report 2024"),
                    capability_date: s("2024-08-14"),
                    field_forcing: None,
                }),
            ),
            node("uat", "UAT1", 80.0, 240.0, Component::Transformer2W(uat)),
            node(
                "sst",
                "SST",
                160.0,
                240.0,
                Component::Transformer2W(station_service),
            ),
            node(
                "aux",
                "AUX",
                80.0,
                300.0,
                Component::Load(Load { mva: Some(35.0) }),
            ),
            node(
                "t3w",
                "T2",
                240.0,
                160.0,
                Component::Transformer3W(three_winding),
            ),
            node(
                "pad",
                "PT1",
                240.0,
                240.0,
                Component::Transformer2W(collector),
            ),
            node(
                "brk",
                "52-PV1",
                240.0,
                280.0,
                Component::Breaker(Breaker {
                    normally_open: false,
                    trip_unit: Some(trip_unit),
                }),
            ),
            node(
                "tiebrk",
                "52-T",
                300.0,
                200.0,
                Component::Breaker(Breaker {
                    normally_open: true,
                    trip_unit: None,
                }),
            ),
            node(
                "pv1",
                "PV1",
                240.0,
                320.0,
                Component::AsyncResource(AsyncResource {
                    technology: AsyncTechnology::SolarPv,
                    unit_mva: Some(2.5),
                    unit_count: Some(20),
                    rated_pf: Some(0.95),
                    rated_kv: Some(0.6),
                    reported_mva: Some(52.0),
                    capability_reference: s("Interconnection agreement, exhibit B"),
                    capability_date: s("2023-03-01"),
                    capability_curve: Some(CapabilityCurve {
                        points: vec![
                            CurvePoint {
                                time_s: 0.0,
                                multiple: 1.1,
                            },
                            CurvePoint {
                                time_s: 10.0,
                                multiple: 1.0,
                            },
                        ],
                        interpolation: CurveInterpolation::LogLog,
                        reference: s("Inverter data sheet DS-2500, section 4"),
                    }),
                }),
            ),
            node(
                "cap",
                "C1",
                300.0,
                320.0,
                Component::ReactiveDevice(ReactiveDevice {
                    kind: ReactiveKind::Statcom,
                    rated_mvar: Some(12.0),
                }),
            ),
            node(
                "ct1",
                "CT1",
                0.0,
                240.0,
                Component::Ct(Ct {
                    primary_a: Some(20000.0),
                    secondary_a: Some(5.0),
                    full_ratio_primary_a: Some(25000.0),
                    connection: Some(CtConnection::Wye),
                    basis: ratio_basis(RatioSource::FieldVerified, "Commissioning report CR-7"),
                }),
            ),
            node(
                "ct2",
                "CT2",
                0.0,
                140.0,
                Component::Ct(Ct {
                    primary_a: Some(2000.0),
                    secondary_a: Some(5.0),
                    full_ratio_primary_a: None,
                    connection: Some(CtConnection::Delta),
                    basis: ratio_basis(RatioSource::Drawing, "E-101"),
                }),
            ),
            node(
                "ctn",
                "CTN",
                0.0,
                320.0,
                Component::Ct(Ct {
                    primary_a: Some(25000.0),
                    ..Ct::default()
                }),
            ),
            node(
                "vt1",
                "VT1",
                40.0,
                240.0,
                Component::Vt(Vt {
                    ratio_primary: Some(24000.0),
                    ratio_secondary: Some(120.0),
                    connection: VtConnection::OpenDelta,
                    basis: ratio_basis(RatioSource::Nameplate, "Photograph 2025-04-02"),
                }),
            ),
            node("r1", "87T", 120.0, 160.0, Component::Relay(relay)),
        ],
        edges: vec![
            wire,
            power("p2", ("tie", "lv"), ("hvbus", "p0")),
            power("p3", ("hvbus", "p1"), ("line", "a")),
            power("p4", ("line", "b"), ("ct2", "a")),
            power("p5", ("ct2", "b"), ("gsu", "hv")),
            power("p6", ("gsu", "lv"), ("ct1", "a")),
            power("p7", ("ct1", "b"), ("j1", "p0")),
            power("p8", ("j1", "p1"), ("g1", "t")),
            power("p9", ("g1", "n"), ("ctn", "a")),
            power("p10", ("j1", "p2"), ("uat", "hv")),
            power("p11", ("uat", "lv"), ("aux", "t")),
            power("p12", ("vt1", "p"), ("j1", "p3")),
            power("p13", ("hvbus", "p2"), ("t3w", "w1")),
            power("p14", ("t3w", "w2"), ("pad", "hv")),
            power("p15", ("pad", "lv"), ("brk", "a")),
            power("p16", ("brk", "b"), ("pv1", "t")),
            power("p17", ("pv1", "t"), ("cap", "t")),
            power("p18", ("t3w", "w3"), ("tiebrk", "a")),
            power("p19", ("j1", "p4"), ("sst", "hv")),
            power("p20", ("j1", "p5"), ("g2", "t")),
            signal("s1", ("ct2", "s"), ("r1", "w1")),
            signal("s2", ("ct1", "s"), ("r1", "w2")),
            signal("s3", ("ctn", "s"), ("r1", "w2")),
            signal("s4", ("vt1", "s"), ("r1", "v")),
        ],
        annotations: vec![Annotation {
            id: s("a1"),
            x: 300.0,
            y: 20.0,
            text: s("Sample one-line"),
        }],
        confirmation: None,
        // As a project converted from a version 1 file keeps them.
        migration_notes: vec![MigrationNote {
            path: s("nodes[20].component.ratioSecondary"),
            message: s("Not entered in the version 1 file; the version 1 default 1 was written."),
        }],
    };
    // The record of the confirmation holds the fingerprint of the inputs
    // that were confirmed; the key itself is outside the fingerprint. The
    // states are those the rules generate for G1, G2 and PV1. Its date is
    // not before any date of the inputs it covers: a later input would
    // lapse it (architecture 21.3, item 2).
    project.confirmation = Some(Confirmation {
        by: s("A. Reviewer"),
        date: s("2026-01-20"),
        fingerprint: crate::study_fingerprint(&project),
        engine_version: s("0.1.0"),
        states: vec![s("g1"), s("g1+g2"), s("out:g1+g2"), s("pv1"), s("out:pv1")],
    });
    project
}

fn relay_elements() -> Vec<ProtectionElement> {
    let mho = DistanceSettings {
        shape: DistanceShape::Mho,
        offset_form: OffsetForm::DiameterAndOffset,
        reach: Some(8.5),
        offset: Some(-1.0),
        unit: ImpedanceUnit::SecondaryOhms,
        mta_deg: Some(85.0),
        load_encroachment: Some(LoadEncroachment::ImpedanceArc {
            reach: Some(5.0),
            positive_angle_deg: Some(40.0),
            negative_angle_deg: Some(-20.0),
        }),
        blinders: Some(Blinders {
            resistive_reach: Some(3.0),
            angle_deg: Some(85.0),
            measure: BlinderMeasure::Perpendicular,
        }),
        ..DistanceSettings::default()
    };
    let lens = DistanceSettings {
        shape: DistanceShape::Lens,
        reach: Some(7.5),
        offset: Some(2.5),
        unit: ImpedanceUnit::PrimaryOhms,
        mta_deg: Some(80.0),
        comparator_angle_deg: Some(75.0),
        load_encroachment: Some(LoadEncroachment::ResistiveReach {
            resistive_reach: Some(4.0),
            angle_deg: Some(30.0),
        }),
        blinders: Some(Blinders::default()),
        ..DistanceSettings::default()
    };
    let quadrilateral = DistanceSettings {
        shape: DistanceShape::Quadrilateral,
        reach: Some(0.12),
        offset: Some(0.01),
        resistive_reach: Some(0.08),
        unit: ImpedanceUnit::PerUnit,
        mta_deg: Some(75.0),
        ..DistanceSettings::default()
    };
    let polygon = DistanceSettings {
        shape: DistanceShape::Polygon,
        unit: ImpedanceUnit::Percent,
        polygon: vec![
            ImpedancePoint { r: 0.0, x: 0.0 },
            ImpedancePoint { r: 6.0, x: 2.0 },
            ImpedancePoint { r: 4.0, x: 12.0 },
            ImpedancePoint { r: -2.0, x: 11.0 },
        ],
        ..DistanceSettings::default()
    };

    vec![
        ProtectionElement {
            current_inputs: vec![s("w2")],
            voltage_input: Some(s("v")),
            direction: Direction::TowardTransmission,
            // The application, the option and the units, each with the
            // reason the override then needs.
            element_override: Some(ElementOverride {
                application: Some(Application::SyncGenerator),
                option: Some(s("1c")),
                units_behind: Some(vec![s("g1")]),
                ..determination(
                    OverrideKind::Calculation,
                    "Relay 21G of the unit protection: the unit rows apply.",
                    "Drawing E-110",
                )
            }),
            simulations: vec![
                simulation(SimulationLocation::GeneratorBus, Some("g1+g2")),
                simulation(SimulationLocation::RemoteEndOfLine, None),
            ],
            notes: s("Backup distance."),
            ..element("e21", "21P1", ElementFunction::Distance(mho))
        },
        ProtectionElement {
            enabled: false,
            voltage_input: Some(s("v")),
            ..element("e21l", "21P2", ElementFunction::Distance(lens))
        },
        ProtectionElement {
            // A criterion and a voltage entered by the user.
            element_override: Some(ElementOverride {
                application: Some(Application::GsuSync),
                option: Some(s("7a")),
                load: Some(EnteredLoad {
                    criterion_mw: Some(805.0),
                    criterion_mvar: Some(1151.3),
                }),
                voltage_kv: Some(20.81),
                ..determination(
                    OverrideKind::Calculation,
                    "Transformer backup protection; criterion from the planning study.",
                    "Calculation C-204",
                )
            }),
            ..element("e21q", "21P3", ElementFunction::Distance(quadrilateral))
        },
        ProtectionElement {
            // An evaluation made outside the tool.
            element_override: Some(determination(
                OverrideKind::OwnEvaluation,
                "Reshaped characteristic evaluated with the relay manufacturer's tool.",
                "Calculation C-311",
            )),
            ..element("e21p", "21P4", ElementFunction::Distance(polygon))
        },
        ProtectionElement {
            current_inputs: vec![s("w1"), s("w2")],
            direction: Direction::TowardTransmission,
            // An election: the option alone, no text.
            element_override: Some(ElementOverride {
                option: Some(s("15a")),
                by: String::new(),
                date: String::new(),
                ..determination(OverrideKind::Calculation, "", "")
            }),
            ..element(
                "e67",
                "67P1",
                ElementFunction::Overcurrent(OvercurrentSettings {
                    kind: OvercurrentKind::Instantaneous50,
                    pickup: Some(1.7),
                    unit: CurrentUnit::MultipleOfCtRating,
                    curve: Some(TimeCurve {
                        definite_time_s: Some(0.0),
                        ..TimeCurve::default()
                    }),
                }),
            )
        },
        ProtectionElement {
            direction: Direction::TowardGeneration,
            element_override: Some(ElementOverride {
                statement_type: Some(StatementType::SchemeCannotTripOnLossOfComms),
                ..determination(
                    OverrideKind::NotSubject,
                    "Supervisory element of a blocking scheme that cannot trip for loss of the channel.",
                    "Logic diagram L-20",
                )
            }),
            ..element(
                "e50",
                "50P2",
                ElementFunction::Overcurrent(OvercurrentSettings {
                    kind: OvercurrentKind::Instantaneous50,
                    pickup: Some(120.0),
                    unit: CurrentUnit::PercentOfBase,
                    curve: None,
                }),
            )
        },
        ProtectionElement {
            current_inputs: vec![s("w2")],
            exclusion: Some(ExclusionClaim {
                exclusion: ExclusionId::E6,
                justification: s("Stator overload element coordinated with C50.13."),
                evidence_reference: s("SS-87T rev 4, sheet 12"),
                supervised_element: None,
            }),
            pickup_tolerance: Some(PickupTolerance::Percent {
                minus_percent: Some(3.0),
                plus_percent: Some(3.0),
            }),
            time_tolerance: Some(TimeTolerance {
                minus_percent: Some(4.0),
                minus_seconds: None,
            }),
            ..element(
                "e51",
                "51P1",
                ElementFunction::Overcurrent(OvercurrentSettings {
                    kind: OvercurrentKind::Time51,
                    pickup: Some(5.5),
                    unit: CurrentUnit::SecondaryAmps,
                    curve: Some(curve(CurveFamily::SelU4)),
                }),
            )
        },
        ProtectionElement {
            exclusion: Some(ExclusionClaim {
                exclusion: ExclusionId::E3,
                justification: s("Fault detector for 21P1."),
                evidence_reference: String::new(),
                supervised_element: Some(s("e21")),
            }),
            ..element(
                "e50fd",
                "50FD",
                ElementFunction::Overcurrent(OvercurrentSettings {
                    kind: OvercurrentKind::Instantaneous50,
                    pickup: Some(1.1),
                    unit: CurrentUnit::MultipleOfNominal,
                    curve: None,
                }),
            )
        },
        ProtectionElement {
            direction: Direction::TowardAuxiliaryLoad,
            element_override: Some(ElementOverride {
                statement_type: Some(StatementType::DoesNotTripGenerator),
                ..determination(
                    OverrideKind::NotSubject,
                    "Trips the auxiliary bus feeder only.",
                    "Logic diagram L-12",
                )
            }),
            ..element(
                "e51u",
                "51UAT",
                ElementFunction::Overcurrent(OvercurrentSettings {
                    kind: OvercurrentKind::Time51,
                    pickup: Some(2400.0),
                    unit: CurrentUnit::PrimaryAmps,
                    curve: Some(TimeCurve {
                        family: CurveFamily::Parametric,
                        time_dial: Some(2.0),
                        equation: Some(CurveEquation {
                            a: Some(28.2),
                            b: Some(0.1217),
                            p: Some(2.0),
                        }),
                        ..TimeCurve::default()
                    }),
                }),
            )
        },
        ProtectionElement {
            element_override: Some(ElementOverride {
                statement_type: Some(StatementType::NotLoadResponsive),
                ..determination(
                    OverrideKind::NotSubject,
                    "Entered for the time-current plot only; ground element.",
                    "Settings file R1-2025-06, group 1",
                )
            }),
            ..element(
                "e51c",
                "51C",
                ElementFunction::Overcurrent(OvercurrentSettings {
                    kind: OvercurrentKind::Time51,
                    pickup: Some(1.2),
                    unit: CurrentUnit::PerUnitOfBase,
                    curve: Some(TimeCurve {
                        family: CurveFamily::Custom,
                        points: vec![
                            CurvePoint {
                                time_s: 100.0,
                                multiple: 1.5,
                            },
                            CurvePoint {
                                time_s: 2.0,
                                multiple: 10.0,
                            },
                        ],
                        points_lower: vec![
                            CurvePoint {
                                time_s: 80.0,
                                multiple: 1.5,
                            },
                            CurvePoint {
                                time_s: 1.6,
                                multiple: 10.0,
                            },
                        ],
                        ..TimeCurve::default()
                    }),
                }),
            )
        },
        ProtectionElement {
            current_inputs: vec![s("w2")],
            voltage_input: Some(s("v")),
            // Another reason than the four statements the standard knows.
            element_override: Some(determination(
                OverrideKind::NotSubject,
                "Out of service since the relay replacement; kept for the record.",
                "Work order WO-5120",
            )),
            ..element(
                "e51vr",
                "51V-R",
                ElementFunction::VoltageRestrained(VoltageRestrainedSettings {
                    pickup: Some(8.5),
                    unit: CurrentUnit::SecondaryAmps,
                    full_restraint_voltage: Some(66.4),
                    voltage_unit: Some(VoltageUnit::SecondaryVoltsLineToNeutral),
                    restraint: Some(RestraintCharacteristic {
                        points: vec![
                            RestraintPoint {
                                voltage_pu: 0.0,
                                multiple: 0.1,
                            },
                            RestraintPoint {
                                voltage_pu: 0.1,
                                multiple: 0.1,
                            },
                            RestraintPoint {
                                voltage_pu: 0.9,
                                multiple: 0.9,
                            },
                            RestraintPoint {
                                voltage_pu: 0.9,
                                multiple: 1.0,
                            },
                        ],
                        reference: s("G60 instruction manual, phase TOC voltage restraint"),
                    }),
                    curve: Some(curve(CurveFamily::IeeeVeryInverse)),
                }),
            )
        },
        ProtectionElement {
            current_inputs: vec![s("w2")],
            voltage_input: Some(s("v")),
            delta_ct_conversion: Some(DeltaCtConversion {
                factor: Some(0.57735),
                angle_deg: Some(0.0),
                reference: s("G60 instruction manual, CT connection"),
            }),
            ..element(
                "e51vc",
                "51V-C",
                ElementFunction::VoltageControlled(VoltageControlledSettings {
                    pickup: Some(3.0),
                    unit: CurrentUnit::SecondaryAmps,
                    control_voltage: Some(72.0),
                    voltage_unit: Some(VoltageUnit::PercentOfNominal),
                    curve: Some(curve(CurveFamily::GeIacVeryInverse)),
                }),
            )
        },
        ProtectionElement {
            element_override: Some(ElementOverride {
                statement_type: Some(StatementType::TransmissionLine),
                ..determination(
                    OverrideKind::NotSubject,
                    "Relay of the networked line L1, which is not used exclusively to export energy.",
                    "One-line E-001",
                )
            }),
            ..element(
                "e51vp",
                "51V-C2",
                ElementFunction::VoltageControlled(VoltageControlledSettings {
                    control_voltage: Some(16.0),
                    voltage_unit: Some(VoltageUnit::PrimaryKvLineToLine),
                    ..VoltageControlledSettings::default()
                }),
            )
        },
    ]
}

// ---------------------------------------------------------------------------
// Evaluation
// ---------------------------------------------------------------------------

/// A quantity of the sample. The raw value is kept to six decimals, so that
/// it is the same number after it was written to JSON and read back.
fn q(value: f64, unit: Unit, text: &str) -> Quantity {
    Quantity {
        value: (value * 1e6).round() / 1e6,
        unit,
        text: s(text),
    }
}

fn node_ref(id: &str, name: &str) -> NodeRef {
    NodeRef {
        id: s(id),
        name: s(name),
    }
}

fn at_node(node_id: &str, path: &str) -> InputRef {
    InputRef {
        target: RefTarget::Node,
        node_id: Some(s(node_id)),
        element_id: None,
        edge_id: None,
        path: s(path),
    }
}

fn at_element(node_id: &str, element_id: &str, path: &str) -> InputRef {
    InputRef {
        target: RefTarget::Element,
        node_id: Some(s(node_id)),
        element_id: Some(s(element_id)),
        edge_id: None,
        path: s(path),
    }
}

// ---------------------------------------------------------------------------
// The evaluation sample: small builders
// ---------------------------------------------------------------------------

fn ids(list: &[&str]) -> Vec<String> {
    list.iter().map(|id| s(id)).collect()
}

fn refs(list: &[(&str, &str)]) -> Vec<NodeRef> {
    list.iter().map(|(id, name)| node_ref(id, name)).collect()
}

// Quantities with the text of architecture 17.4.

fn kv(value: f64) -> Quantity {
    q(value, Unit::Kv, &format!("{value:.3} kV"))
}

fn amps(value: f64) -> Quantity {
    let text = if value < 10_000.0 {
        format!("{value:.1} A")
    } else {
        format!("{value:.0} A")
    };
    q(value, Unit::APrimary, &text)
}

fn a_sec(value: f64) -> Quantity {
    q(value, Unit::ASecondary, &format!("{value:.3} A sec"))
}

fn ohm_pri(value: f64) -> Quantity {
    q(value, Unit::OhmPrimary, &format!("{value:.4} ohm pri"))
}

fn ohm_sec(value: f64) -> Quantity {
    q(value, Unit::OhmSecondary, &format!("{value:.3} ohm sec"))
}

fn mva(value: f64) -> Quantity {
    q(value, Unit::Mva, &format!("{value:.2} MVA"))
}

fn mw(value: f64) -> Quantity {
    q(value, Unit::Mw, &format!("{value:.2} MW"))
}

fn mvar(value: f64) -> Quantity {
    q(value, Unit::Mvar, &format!("{value:.2} Mvar"))
}

fn pu(value: f64) -> Quantity {
    q(value, Unit::PerUnit, &format!("{value:.5} pu"))
}

/// A margin or a clearance: one decimal, always with its sign.
fn margin(value: f64) -> Quantity {
    q(value, Unit::Percent, &format!("{value:+.1} %"))
}

fn percent(value: f64) -> Quantity {
    q(value, Unit::Percent, &format!("{value:.2} %"))
}

fn deg(value: f64) -> Quantity {
    q(value, Unit::Degree, &format!("{value:.2} deg"))
}

fn seconds(value: f64) -> Quantity {
    let text = if value < 10.0 {
        format!("{value:.3} s")
    } else {
        format!("{value:.1} s")
    };
    q(value, Unit::Second, &text)
}

fn number(value: f64) -> Quantity {
    q(value, Unit::Dimensionless, &format!("{value:.4}"))
}

fn load(p: f64, reactive: f64) -> LoadPoint {
    LoadPoint {
        p_mw: mw(p),
        q_mvar: mvar(reactive),
        s_mva: mva(crate::calc::math::hypot(p, reactive)),
        angle_deg: deg(crate::calc::complex::Complex::new(p, reactive).arg_deg()),
    }
}

fn function_text(function: FunctionCode) -> &'static str {
    match function {
        FunctionCode::Distance => "21",
        FunctionCode::Instantaneous => "50",
        FunctionCode::TimeOvercurrent => "51",
        FunctionCode::DirectionalInstantaneous => "67 (instantaneous)",
        FunctionCode::DirectionalTimeOvercurrent => "67 (time)",
        FunctionCode::VoltageRestrained => "51V-R",
        FunctionCode::VoltageControlled => "51V-C",
        FunctionCode::TripUnitLongTime => "L",
        FunctionCode::TripUnitShortTime => "S",
        FunctionCode::TripUnitInstantaneous => "I",
    }
}

fn input(
    id: &str,
    label: &str,
    source: (&str, &str),
    installed: &str,
    programmed: &str,
) -> InputUse {
    InputUse {
        input_id: s(id),
        input_label: s(label),
        sources: vec![node_ref(source.0, source.1)],
        installed_ratio: s(installed),
        programmed_ratio: s(programmed),
        mismatch: false,
        reference: false,
    }
}

/// The first current input an element names: its reference input.
fn reference_input(use_of: InputUse) -> InputUse {
    InputUse {
        reference: true,
        ..use_of
    }
}

fn no_derivation() -> Derivation {
    Derivation {
        current_inputs: Vec::new(),
        voltage_input: None,
        cut_device_ids: Vec::new(),
        split: None,
        behind_node_ids: Vec::new(),
        grid_node_ids: Vec::new(),
        relay_location_node_ids: Vec::new(),
        location_class: None,
        generation_type: None,
        zone_unit_ids: Vec::new(),
        application_rule: None,
        simulation_location: None,
        nominal_kv: None,
        nominal_source: None,
        path_to_grid: Vec::new(),
        transformers: Vec::new(),
        description: String::new(),
    }
}

fn impedance(pair: &str, base: f64, r: f64, x: f64, source: ImpedanceSource) -> ImpedanceUsed {
    ImpedanceUsed {
        pair: s(pair),
        base_mva: mva(base),
        r_pu: pu(r),
        x_pu: pu(x),
        x_over_r: (r > 0.0).then(|| number(x / r)),
        source,
        lookup_mva: None,
        out_of_range: false,
        text: format!("{r:.5} + j{x:.5} pu on {base:.2} MVA"),
    }
}

fn transformer(
    node: (&str, &str),
    role: TransformerRole,
    ports: (&str, &str),
    voltages: (f64, f64),
    tap_basis: &str,
    impedance: ImpedanceUsed,
) -> TransformerOnPath {
    TransformerOnPath {
        id: s(node.0),
        name: s(node.1),
        role: Some(role),
        relay_side_port: s(ports.0),
        grid_side_port: s(ports.1),
        relay_side_kv: Some(kv(voltages.0)),
        grid_side_kv: Some(kv(voltages.1)),
        ratio: Some(number(voltages.0 / voltages.1)),
        tap_basis: s(tap_basis),
        in_ratio_chain: true,
        impedance: Some(impedance),
    }
}

fn sync_unit(
    node: (&str, &str),
    nameplate: f64,
    pf: f64,
    rated_kv: f64,
    reported: f64,
    elected: Option<f64>,
) -> SyncUnitSummary {
    SyncUnitSummary {
        node_id: s(node.0),
        name: s(node.1),
        nameplate_mva: Some(mva(nameplate)),
        rated_pf: Some(number(pf)),
        rated_kv: Some(kv(rated_kv)),
        reported_mw: Some(mw(reported)),
        elected_mw: elected.map(mw),
        mw_basis: Some(mw(elected.unwrap_or(reported))),
        nameplate_mw: Some(mw(nameplate * pf)),
        capability_reference: s("MOD-025 test report 2024"),
        capability_date: s("2024-08-14"),
        has_simulation: false,
    }
}

fn async_unit(
    node: (&str, &str),
    unit: f64,
    count: u32,
    pf: f64,
    rated_kv: f64,
) -> AsyncUnitSummary {
    AsyncUnitSummary {
        node_id: s(node.0),
        name: s(node.1),
        unit_mva: Some(mva(unit)),
        unit_count: Some(count),
        rated_pf: Some(number(pf)),
        rated_kv: Some(kv(rated_kv)),
        nameplate_mva: Some(mva(unit * f64::from(count))),
        reported_mva: None,
        mva_basis: Some(mva(unit * f64::from(count))),
        capability_reference: s("Interconnection agreement, exhibit B"),
        capability_date: s("2023-03-01"),
        has_capability_curve: false,
    }
}

fn generation(
    generation_type: GenerationType,
    synchronous: Vec<SyncUnitSummary>,
    asynchronous: Vec<AsyncUnitSummary>,
) -> GenerationBehind {
    let sum = |values: Vec<f64>| (!values.is_empty()).then(|| values.iter().sum::<f64>());
    let sync_mw = sum(synchronous
        .iter()
        .filter_map(|u| u.mw_basis.as_ref().map(|q| q.value))
        .collect());
    let sync_nameplate_mw = sum(synchronous
        .iter()
        .filter_map(|u| u.nameplate_mw.as_ref().map(|q| q.value))
        .collect());
    let async_mva = sum(asynchronous
        .iter()
        .filter_map(|u| u.mva_basis.as_ref().map(|q| q.value))
        .collect());
    GenerationBehind {
        generation_type,
        synchronous,
        asynchronous,
        reactive_devices: Vec::new(),
        reactive_devices_included: false,
        sync_mw: sync_mw.map(mw),
        sync_nameplate_mw: sync_nameplate_mw.map(mw),
        async_mva: async_mva.map(mva),
        reactive_device_mvar: None,
    }
}

/// The statcom C1 behind the element, as part of the criterion.
fn with_c1(mut behind: GenerationBehind) -> GenerationBehind {
    behind.reactive_devices = vec![ReactiveSummary {
        node_id: s("c1"),
        name: s("C1"),
        kind: ReactiveKind::Statcom,
        rated_mvar: Some(mvar(12.0)),
    }];
    behind.reactive_devices_included = true;
    behind.reactive_device_mvar = Some(mvar(12.0));
    behind
}

/// A relay or a trip unit of the sample, with what all its elements share.
struct Place {
    id: &'static str,
    name: &'static str,
    kind: DeviceKind,
    derivation: Derivation,
    application: Option<Application>,
    generation: Option<GenerationBehind>,
}

impl Place {
    fn element(
        &self,
        id: &str,
        label: &str,
        function: FunctionCode,
        direction: Direction,
        status: Status,
        status_code: StatusCode,
    ) -> ElementResult {
        ElementResult {
            device_id: s(self.id),
            device_name: s(self.name),
            device_kind: self.kind,
            element_id: s(id),
            element_label: s(label),
            enabled: true,
            function,
            function_text: s(function_text(function)),
            direction,
            setting_group: s("1"),
            status,
            status_code,
            status_reason: crate::catalog::status_codes()
                .into_iter()
                .find(|info| info.code == status_code)
                .map(|info| info.when)
                .unwrap_or_default(),
            extends_table1: false,
            not_supported: Vec::new(),
            override_result: None,
            derivation: Some(self.derivation.clone()),
            application: self.application,
            generation: self.generation.clone(),
            uats: Vec::new(),
            configurations: Vec::new(),
            inputs: Vec::new(),
            settings: Vec::new(),
            options: Vec::new(),
            governing_option: None,
            governing_basis: None,
            options_met: Vec::new(),
            elected_option: None,
            exclusion: None,
            basis: Vec::new(),
            missing: Vec::new(),
            rx_plot: None,
            tcc_plot: None,
            diagnostics: Vec::new(),
        }
    }
}

/// The Table 1 rows of an option; two for a hybrid pair such as `14a+17`.
fn rows(option: &str) -> Vec<Table1Row> {
    let catalogue = crate::catalog::options();
    option
        .split('+')
        .filter_map(|id| catalogue.iter().find(|info| info.id == id))
        .map(|info| Table1Row {
            option: info.id.clone(),
            application_text: info.application_text.clone(),
            relay_type_text: info.relay_type_text.clone(),
            bus_voltage_text: info.bus_voltage_text.clone(),
            setting_criteria_text: info.setting_criteria_text.clone(),
        })
        .collect()
}

/// An option of the cell that is not calculated.
fn option(id: &str, availability: Availability, reason: &str) -> OptionResult {
    let first = id.split('+').next().unwrap_or(id);
    OptionResult {
        option: s(id),
        rows: rows(id),
        precision_rank: crate::catalog::options()
            .into_iter()
            .find(|info| info.id == first)
            .map(|info| info.precision_rank)
            .unwrap_or_default(),
        availability,
        availability_reason: s(reason),
        missing: Vec::new(),
        elected: false,
        governing: false,
        entered_criterion: false,
        least_restrictive: false,
        configurations: Vec::new(),
        governing_configuration_id: None,
        voltage: None,
        load: None,
        steps: Vec::new(),
        limit: None,
        compared_setting: None,
        pass: None,
        margin_percent: None,
        restraint: None,
        characteristic: None,
        basis: Vec::new(),
        notes: Vec::new(),
    }
}

/// A voltage basis with its kind, its value and its text and nothing else.
fn voltage(kind: VoltageKind, value: Option<f64>, text: &str) -> VoltageBasis {
    VoltageBasis {
        kind,
        voltage_kv: value.map(kv),
        per_unit: None,
        nominal_kv: None,
        nominal_source: None,
        nominal_source_node: None,
        ratio_product: None,
        ratio_transformer_ids: Vec::new(),
        method: None,
        iterations: None,
        simulation_reference: String::new(),
        text: s(text),
    }
}

/// The voltage of an "a" option: a per-unit value of a nominal voltage,
/// referred through the ratio chain where there is one.
fn nominal_voltage(
    kind: VoltageKind,
    per_unit: f64,
    nominal: f64,
    source: (NominalSource, (&str, &str)),
    chain: Option<(f64, &str)>,
) -> VoltageBasis {
    let ratio = chain.map_or(1.0, |(ratio, _)| ratio);
    let nominal_text = kv(nominal).text;
    let text = match chain {
        Some((ratio, _)) => format!("{per_unit:.2} pu x {nominal_text} x {ratio:.4}"),
        None => format!("{per_unit:.2} pu x {nominal_text}"),
    };
    VoltageBasis {
        per_unit: Some(pu(per_unit)),
        nominal_kv: Some(kv(nominal)),
        nominal_source: Some(source.0),
        nominal_source_node: Some(node_ref(source.1 .0, source.1 .1)),
        ratio_product: chain.map(|(ratio, _)| number(ratio)),
        ratio_transformer_ids: chain
            .map(|(_, transformer)| ids(&[transformer]))
            .unwrap_or_default(),
        ..voltage(kind, Some(per_unit * nominal * ratio), &text)
    }
}

fn limit(
    kind: LimitKind,
    primary: Option<Quantity>,
    secondary: Option<Quantity>,
    statement: &str,
) -> Limit {
    Limit {
        kind,
        in_setting_unit: secondary
            .as_ref()
            .or(primary.as_ref())
            .map(|quantity| quantity.text.clone())
            .unwrap_or_default(),
        primary,
        secondary,
        load_angle_deg: None,
        max_reach_at_mta: None,
        statement: s(statement),
    }
}

/// The limit of a current option: the pickup must be above it.
fn min_pickup(primary: f64, ratio: f64) -> Limit {
    limit(
        LimitKind::MinPickup,
        Some(amps(primary)),
        Some(a_sec(primary / ratio)),
        &format!("The pickup must be above {}.", amps(primary).text),
    )
}

/// The limit of an impedance option: the reach at the load angle must be
/// below it.
fn max_impedance(
    primary: f64,
    secondary_per_primary: f64,
    criterion: &LoadPoint,
    mta: f64,
) -> Limit {
    let secondary = primary * secondary_per_primary;
    let at_mta = secondary / crate::calc::math::cos((mta - criterion.angle_deg.value).to_radians());
    Limit {
        load_angle_deg: Some(criterion.angle_deg.clone()),
        max_reach_at_mta: Some(ohm_sec(at_mta)),
        ..limit(
            LimitKind::MaxImpedance,
            Some(ohm_pri(primary)),
            Some(ohm_sec(secondary)),
            &format!(
                "The reach at the load angle of {} must be below {}.",
                criterion.angle_deg.text,
                ohm_sec(secondary).text
            ),
        )
    }
}

/// An option calculated in one configuration, which governs: the voltage,
/// the criterion, the step that forms the limit, the limit and the margin.
/// The outcome takes the id and the name of the configuration of its
/// element in [`name_outcomes`].
fn calculated(
    id: &str,
    behind: &[&str],
    voltage: VoltageBasis,
    criterion: Option<LoadPoint>,
    limit: Limit,
    setting: &str,
    margin_percent: f64,
) -> OptionResult {
    let pass = margin_percent > 0.0;
    let shown = limit.primary.clone().or_else(|| limit.secondary.clone());
    let first = id.split('+').next().unwrap_or(id);
    let (symbol, formula) = match limit.kind {
        LimitKind::MaxImpedance => ("Z_lim", "V^2 / S_c"),
        LimitKind::MinPickup => ("I_lim", "S_c / (sqrt(3) x V)"),
        LimitKind::MaxVoltage => ("V_lim", "0.75 x V"),
        LimitKind::CharacteristicClearance => {
            ("clearance", "(I_relay - I_capability) / I_capability")
        }
    };
    let mut basis = Vec::new();
    if !["3", "5b", "6", "13a", "13b"].contains(&first) {
        basis.push(s("assumption:limit-from-criterion-and-voltage"));
    }
    basis.push(s("assumption:strict-comparison"));
    let reference = match id.split_once('+') {
        Some((synchronous, asynchronous)) => {
            format!("Table 1, Options {synchronous} and {asynchronous}")
        }
        None => format!("Table 1, Option {id}"),
    };
    OptionResult {
        configurations: vec![ConfigurationOutcome {
            configuration_id: String::new(),
            configuration_name: String::new(),
            in_service_behind: ids(behind),
            in_service_through_transformer: Vec::new(),
            transformer_flows: Vec::new(),
            load: criterion.clone(),
            voltage_kv: voltage.voltage_kv.clone(),
            voltage_pu: voltage.per_unit.clone(),
            limit: shown.clone(),
            pass: Some(pass),
            margin_percent: Some(margin(margin_percent)),
            restraint: None,
            governing: true,
            calculated: true,
            note: String::new(),
        }],
        governing_configuration_id: None,
        steps: vec![CalcStep {
            symbol: s(symbol),
            description: limit.statement.clone(),
            formula: s(formula),
            substitution: match (&criterion, &voltage.voltage_kv) {
                (Some(criterion), Some(volts)) => {
                    format!("{} and {}", criterion.s_mva.text, volts.text)
                }
                (None, Some(volts)) => volts.text.clone(),
                _ => s("values of the equipment behind the element"),
            },
            result: shown
                .as_ref()
                .map(|quantity| quantity.text.clone())
                .unwrap_or_default(),
            value: shown.as_ref().map(|quantity| quantity.value),
            angle_deg: None,
            unit: shown.as_ref().map(|quantity| quantity.unit),
            reference,
            basis,
        }],
        voltage: Some(voltage),
        load: criterion,
        limit: Some(limit),
        compared_setting: Some(s(setting)),
        pass: Some(pass),
        margin_percent: Some(margin(margin_percent)),
        ..option(id, Availability::Available, "")
    }
}

/// An entry of the list of [`in_configurations`]: the units behind the
/// element that are in service, the limit and the margin where they differ
/// from those of the governing configuration, and a note.
type InConfiguration<'a> = (&'a [&'a str], Option<(Quantity, f64)>, &'a str);

/// The same option in every configuration of its element, in their order.
/// `calculated` wrote the outcome of the governing configuration. Each
/// entry gives the units behind the element that are in service, the limit
/// and the margin where they differ from those of the governing
/// configuration, and a note. The first entry without other numbers
/// governs: the margin of every other is larger or equal.
fn in_configurations(mut option: OptionResult, list: &[InConfiguration]) -> OptionResult {
    let governing = option.configurations[0].clone();
    let smallest = governing.margin_percent.as_ref().map(|margin| margin.value);
    let mut marked = false;
    option.configurations = list
        .iter()
        .map(|(behind, other, text)| {
            let mut outcome = governing.clone();
            outcome.in_service_behind = ids(behind);
            outcome.note = s(text);
            outcome.governing = other.is_none() && !marked;
            marked |= outcome.governing;
            if let Some((limit, margin_percent)) = other {
                assert!(Some(*margin_percent) >= smallest, "{}", option.option);
                outcome.limit = Some(limit.clone());
                outcome.pass = Some(*margin_percent > 0.0);
                outcome.margin_percent = Some(margin(*margin_percent));
            }
            outcome
        })
        .collect();
    assert!(marked, "{}: no configuration governs", option.option);
    option
}

/// A setting of an element with its conversion.
fn setting(
    place: &Place,
    element: &str,
    id: &str,
    quantity: &str,
    entered: &str,
    secondary: Quantity,
    primary: Quantity,
) -> SettingInterpretation {
    SettingInterpretation {
        id: s(id),
        at: at_element(place.id, element, &format!("function.{id}")),
        role: SettingRole::Tested,
        quantity: s(quantity),
        entered: s(entered),
        relay_secondary: Some(secondary),
        angle_deg: None,
        actual_primary: Some(primary.clone()),
        programmed_primary: Some(primary),
        ct_mismatch: false,
        vt_mismatch: false,
        steps: Vec::new(),
    }
}

/// The pickup of an overcurrent element, entered in secondary amperes.
fn pickup(place: &Place, element: &str, primary: f64, ratio: f64) -> SettingInterpretation {
    let secondary = a_sec(primary / ratio);
    setting(
        place,
        element,
        "pickup",
        "Pickup",
        &secondary.text.clone(),
        secondary,
        amps(primary),
    )
}

fn note(severity: Severity, code: DiagnosticCode, message: &str, at: InputRef) -> Diagnostic {
    Diagnostic {
        severity,
        code,
        message: s(message),
        at: Some(at),
        related: Vec::new(),
    }
}

fn missing(
    at: InputRef,
    kind: MissingKind,
    expects: &str,
    node_name: &str,
    description: &str,
    needed_by: &[&str],
    required: bool,
) -> MissingInput {
    MissingInput {
        at,
        kind,
        expects: s(expects),
        node_name: s(node_name),
        description: s(description),
        needed_by: ids(needed_by),
        required,
    }
}

/// A "not supported" reason with the texts of the catalogue.
fn unsupported(code: NotSupportedCode, related: &[&str], lifted: bool) -> NotSupportedReason {
    let info = crate::catalog::not_supported()
        .into_iter()
        .find(|info| info.code == code)
        .expect("a reason of the catalogue");
    NotSupportedReason {
        code,
        text: info.text,
        way_forward: info.way_forward,
        related: ids(related),
        lifted,
    }
}

/// An exclusion claim with the text of the catalogue.
fn claim(
    number: u8,
    justification: &str,
    evidence: &str,
    check: ExclusionCheck,
    detail: &str,
    effective: bool,
) -> ExclusionResult {
    let info = crate::catalog::exclusions()
        .into_iter()
        .find(|info| info.number == number)
        .expect("an exclusion of the catalogue");
    ExclusionResult {
        exclusion: info.id,
        number,
        text: info.text,
        justification: s(justification),
        evidence_reference: s(evidence),
        check,
        check_detail: s(detail),
        supervised_element: None,
        supervised_by_override: false,
        effective,
    }
}

/// A claim of Exclusion 1, 2, 4 or 5: the tool cannot check it.
fn claimed(
    mut element: ElementResult,
    number: u8,
    justification: &str,
    evidence: &str,
) -> ElementResult {
    element.exclusion = Some(claim(
        number,
        justification,
        evidence,
        ExclusionCheck::NotCheckable,
        "Claimed by the entity, not verified by the tool.",
        true,
    ));
    element.diagnostics.push(note(
        Severity::Info,
        DiagnosticCode::ExclusionNotVerified,
        &format!(
            "Exclusion {number} is claimed for {}; the tool cannot check it.",
            element.element_label
        ),
        at_element(&element.device_id, &element.element_id, "exclusion"),
    ));
    element
}

fn field(
    field: OverrideField,
    entered: &str,
    determined: Option<&str>,
    ratio: Option<f64>,
) -> OverriddenField {
    OverriddenField {
        field,
        entered: s(entered),
        determined: determined.map(s),
        ratio: ratio.map(number),
    }
}

fn without(
    status: Status,
    status_code: StatusCode,
    application: Option<Application>,
    verdict: Option<(&str, f64)>,
    reasons: &[NotSupportedCode],
    errors: &[DiagnosticCode],
) -> WithoutOverride {
    WithoutOverride {
        status,
        status_code,
        application,
        governing_option: verdict.map(|(option, _)| s(option)),
        margin_percent: verdict.map(|(_, percent)| margin(percent)),
        not_supported: reasons.to_vec(),
        errors: errors.to_vec(),
    }
}

/// An override that needs a reason, as entered, beside the run without it.
fn determination_result(
    kind: OverrideKind,
    statement_type: Option<StatementType>,
    fields: Vec<OverriddenField>,
    without_override: WithoutOverride,
    reason: &str,
    reference: &str,
) -> OverrideResult {
    OverrideResult {
        kind,
        statement_type,
        self_contained: false,
        fields,
        without_override,
        reason: s(reason),
        reference: s(reference),
        by: s("A. Reviewer"),
        date: s("2026-02-03"),
    }
}

fn series(
    id: &str,
    label: &str,
    role: TccRole,
    element: Option<&str>,
    option: Option<&str>,
    points: &[(f64, f64)],
) -> TccSeries {
    TccSeries {
        id: s(id),
        label: s(label),
        role,
        element_id: element.map(s),
        option: option.map(s),
        points: points
            .iter()
            .map(|&(current_a, time_s)| TccPoint { current_a, time_s })
            .collect(),
    }
}

fn marker(
    label: &str,
    role: TccMarkerRole,
    option: Option<&str>,
    current_a: f64,
    time_s: Option<f64>,
) -> TccMarker {
    TccMarker {
        label: s(label),
        role,
        option: option.map(s),
        current_a,
        time_s,
    }
}

fn shape(
    id: &str,
    role: RxRole,
    option: Option<&str>,
    closed: bool,
    points: &[(f64, f64)],
) -> RxShape {
    RxShape {
        id: s(id),
        role,
        option: option.map(s),
        closed,
        open_ended: false,
        points: points.iter().map(|&(r, x)| RxPoint { r, x }).collect(),
    }
}

// ---------------------------------------------------------------------------
// The evaluation sample: the station
// ---------------------------------------------------------------------------

/// The study-level data of the station of [`full_evaluation`]: its
/// identification, its compliance choices, its operating configurations and
/// the assumptions and notes of the user. A project file without its
/// diagram: the station is described in words at [`full_evaluation`].
pub fn sample_study() -> Project {
    let by_reviewer = |entry: &str, text: &str, written_for: &str| BasisNote {
        entry: s(entry),
        text: s(text),
        written_for: s(written_for),
        by: s("B. Reviewer"),
        date: s("2026-02-05"),
    };
    Project {
        info: ProjectInfo {
            facility_name: s("Sample Station"),
            entity_name: s("Sample Generation LLC"),
            functions: vec![FunctionalEntity::GeneratorOwner],
            capability_reference: s("Capability report CR-7"),
            document_number: s("PRC025-SS-001"),
            revision: s("B"),
            study_date: s("2026-02-10"),
            prepared_by: Signatory {
                name: s("A. Reviewer"),
                title: s("Protection engineer"),
                date: s("2026-02-10"),
            },
            ..ProjectInfo::default()
        },
        study: StudySettings {
            // Entered, the stricter reading.
            restraint_evaluation: Some(RestraintEvaluation::AtCalculatedVoltage),
            // Entered and equal to the default of the software.
            capability_sum: Some(CapabilitySum::VectorAtRatedPowerFactor),
            // The other two choices are not entered.
            ..StudySettings::default()
        },
        // G3 runs only with G1 or G2. The changes stand in the order of the
        // states they name (architecture 7, item 4).
        operating_configurations: OperatingConfigurations {
            dependences: vec![UnitDependence {
                unit: s("g3"),
                runs_only_with: ids(&["g1", "g2"]),
            }],
            changes: vec![
                deselected(&["g1"], &["g2", "g3"], REASON_SIMPLE_CYCLE),
                deselected(&["g2"], &["g1", "g3"], REASON_SIMPLE_CYCLE),
                deselected(&["g1", "g2"], &["g3"], REASON_SIMPLE_CYCLE),
                ConfigurationChange {
                    in_service: ids(&["g1", "g3"]),
                    out_of_service: ids(&["g2"]),
                    real_power: vec![UnitRealPower {
                        unit: s("g3"),
                        mw: G3_MW_WITH_G1,
                        reference: s(REFERENCE_G3_MW),
                    }],
                    ..ConfigurationChange::default()
                },
                deselected(&["g2", "g3"], &["g1"], REASON_WITHOUT_G1),
                deselected(&[], &["g1", "g2", "g3"], REASON_ALL_OUT),
            ],
        },
        assumptions: vec![
            UserAssumption {
                id: s("ua-1"),
                title: s("Criterion of the UAT feeder of block 2"),
                statement: s("The feeder of 51U2 supplies UAT2A, UAT2B, UAT2C and load LD2. The criterion entered for it is 150 % of the three nameplate ratings plus the rating of LD2."),
                applies_to: ids(&["u2-51"]),
                reference: s("Calc sheet CS-U2 rev 1"),
                by: s("A. Reviewer"),
                date: s("2026-02-03"),
            },
            UserAssumption {
                id: s("ua-2"),
                title: s("Capability data"),
                statement: s("The capabilities are those reported to the Transmission Planner for 2026."),
                applies_to: Vec::new(),
                reference: s("Capability report CR-7"),
                by: s("A. Reviewer"),
                date: s("2026-02-03"),
            },
        ],
        basis_notes: vec![
            by_reviewer(
                "choice:capability-sum",
                "Agreed with the Transmission Planner.",
                "vectorAtRatedPowerFactor",
            ),
            // Written before the choice was changed: no longer current.
            by_reviewer(
                "choice:restrained-overcurrent-voltage",
                "The pickup setting is compared, as in the example of the standard.",
                "atFullVoltage",
            ),
            by_reviewer(
                "assumption:typical-x-over-r-curve",
                "No test report of T1 gives the resistance.",
                "",
            ),
            // The conversion is no longer entered: the entry is gone.
            by_reviewer(
                "input:delta-ct-conversion",
                "Factor of the delta-connected CTs of 51V taken from drawing E-101.",
                "g1-51v=1.7321",
            ),
        ],
        // The generating units of the station, in their file order. The
        // operating configurations are formed from them (architecture 7).
        // Then relay 11G1, whose entry forms were taken from a relay
        // preset: every element of such a relay lists the register entry
        // `manufacturer-curve-constants` (architecture 22.1). The elements
        // of that relay and the rest of the diagram are not drawn in this
        // study. Last relay 51PV, which has no preset, with its element
        // 51F: the time curve of the element is of an SEL family and the
        // test of Option 5b reads it, which is the other half of the same
        // rule. Its CTs are not drawn.
        nodes: vec![
            sample_synchronous("g1", 903.0, 0.85, 22.0, 700.0, Some(710.0)),
            sample_synchronous("g2", 250.0, 0.9, 18.0, 225.0, None),
            sample_synchronous("g3", 40.0, 0.8, 13.8, 32.0, None),
            sample_resource("pv1", 2.5, 20, None),
            sample_resource("bess1", 2.0, 10, Some(20.0)),
            node(
                "rg1",
                "11G1",
                0.0,
                0.0,
                Component::Relay(Relay {
                    manufacturer: s("SEL"),
                    model: s("SEL-700G"),
                    preset: s("sel"),
                    ..Relay::default()
                }),
            ),
            node(
                "rpv",
                "51PV",
                0.0,
                0.0,
                Component::Relay(Relay {
                    manufacturer: String::new(),
                    model: s("Feeder protection"),
                    elements: vec![sample_feeder_element()],
                    ..Relay::default()
                }),
            ),
        ],
        ..crate::new_project()
    }
}

/// Element 51F of relay 51PV as the study enters it: the pickup, the
/// tolerances and the time curve that the result of `pv-51` shows. The curve
/// is of the family `selU3`, whose constants are manufacturer data
/// (architecture 14.1): with the time dial 3.75 the element operates in
/// 12.0 s at 1.5 times pickup.
fn sample_feeder_element() -> ProtectionElement {
    ProtectionElement {
        pickup_tolerance: Some(PickupTolerance::Percent {
            minus_percent: Some(3.0),
            plus_percent: Some(3.0),
        }),
        time_tolerance: Some(TimeTolerance {
            minus_percent: Some(5.0),
            minus_seconds: Some(0.0),
        }),
        ..element(
            "pv-51",
            "51F",
            ElementFunction::Overcurrent(OvercurrentSettings {
                kind: OvercurrentKind::Time51,
                pickup: Some(4.792),
                unit: CurrentUnit::SecondaryAmps,
                curve: Some(TimeCurve {
                    family: CurveFamily::SelU3,
                    time_dial: Some(3.75),
                    ..TimeCurve::default()
                }),
            }),
        )
    }
}

/// Whether the time curve the study enters for an element is of a family
/// whose constants are manufacturer data: `selU1` to `selU5`, `geIac...`
/// and `geAnsi...` (architecture 14.1 and 22.1). Read from the study, by
/// the name of the family as the file writes it.
pub fn curve_of_a_manufacturer(study: &Project, element_id: &str) -> bool {
    study
        .nodes
        .iter()
        .filter_map(|node| match &node.component {
            Component::Relay(relay) => Some(&relay.elements),
            Component::Breaker(breaker) => breaker.trip_unit.as_ref().map(|unit| &unit.elements),
            _ => None,
        })
        .flatten()
        .filter(|element| element.id == element_id)
        .filter_map(|element| match &element.function {
            ElementFunction::Overcurrent(settings) => settings.curve.as_ref(),
            ElementFunction::VoltageRestrained(settings) => settings.curve.as_ref(),
            ElementFunction::VoltageControlled(settings) => settings.curve.as_ref(),
            ElementFunction::Distance(_) => None,
        })
        .any(|curve| {
            let family = serde_json::to_value(curve.family).unwrap_or_default();
            let family = family.as_str().unwrap_or_default();
            ["selU", "geIac", "geAnsi"]
                .iter()
                .any(|prefix| family.starts_with(prefix))
        })
}

/// Whether the result of an element holds a test of Option 5b or a check
/// of Exclusion 6 or 7 that was made: the two places where the engine reads
/// the operating time of a curve (architecture 10.2, 14.4 and 15).
pub fn reads_the_operating_time(element: &ElementResult) -> bool {
    let option_5b = element
        .options
        .iter()
        .any(|option| option.option == "5b" && option.availability == Availability::Available);
    let check_made = element.exclusion.as_ref().is_some_and(|exclusion| {
        matches!(exclusion.number, 6 | 7)
            && matches!(
                exclusion.check,
                ExclusionCheck::Verified | ExclusionCheck::Failed
            )
    });
    option_5b || check_made
}

/// A synchronous unit of the sample station, with the data its summary in
/// the element results shows. Its name is its id in capitals.
fn sample_synchronous(
    id: &str,
    nameplate: f64,
    pf: f64,
    rated_kv: f64,
    reported: f64,
    elected: Option<f64>,
) -> Node {
    let unit = SyncGenerator {
        nameplate_mva: Some(nameplate),
        rated_pf: Some(pf),
        rated_kv: Some(rated_kv),
        gross_mw_reported: Some(reported),
        elected_mw: elected,
        capability_reference: s("MOD-025 test report 2024"),
        capability_date: s("2024-08-14"),
        ..SyncGenerator::default()
    };
    node(
        id,
        &id.to_uppercase(),
        0.0,
        0.0,
        Component::SyncGenerator(unit),
    )
}

/// An asynchronous resource symbol of the sample station.
fn sample_resource(id: &str, unit_mva: f64, count: u32, reported: Option<f64>) -> Node {
    let resource = AsyncResource {
        unit_mva: Some(unit_mva),
        unit_count: Some(count),
        rated_pf: Some(0.95),
        rated_kv: Some(0.6),
        reported_mva: reported,
        capability_reference: s("Interconnection agreement, exhibit B"),
        capability_date: s("2023-03-01"),
        ..AsyncResource::default()
    };
    node(
        id,
        &id.to_uppercase(),
        0.0,
        0.0,
        Component::AsyncResource(resource),
    )
}

const REASON_T1_21: &str = "Criterion and voltage from the field-forcing study of G1.";
const REASON_T2A: &str =
    "T2A and T2B share the output of G2; each relay is evaluated for the whole unit.";

fn above(setting: f64, limit: f64) -> f64 {
    (setting - limit) / limit * 100.0
}

// The operating configurations of the station (architecture 7), worked out
// by hand from the units G1, G2, G3, PV1 and BESS1 in this file order and
// the one dependence "G3 runs only with G1 or G2".
//
// Groups (item 3): {G1, G2, G3}, joined by the dependence, and the
// asynchronous resources {PV1, BESS1}.
//
// States of the first group (item 4), the sets in which G3 has G1 or G2 in
// service, those without G3 first, fewer units first, then by file
// position, out of service last:
//   g1            "Simple cycle G1"              de-selected
//   g2            "Simple cycle G2"              de-selected
//   g1+g2         "Simple cycle G1 + G2"         de-selected
//   g1+g3         "1x1 with G1"                  evaluated, G3 at 20 MW entered
//   g2+g3         "1x1 with G2"                  de-selected
//   g1+g2+g3      "2x1"                          evaluated
//   out:g1+g2+g3  "G1 + G2 + G3 out of service"  de-selected
// "1x1" names two states and therefore carries the unit without a
// dependence; "2x1" names one. States of the resources:
//   pv1+bess1      "Asynchronous resources"                 evaluated
//   out:pv1+bess1  "Asynchronous resources out of service"  evaluated
//
// Configurations of an element (item 8): one evaluated state of every
// group that has a unit among its relevant units R, read for R alone, the
// combinations without a unit behind the element left out, equal
// combinations merged, more units of R in service first.
const REASON_SIMPLE_CYCLE: &str =
    "The plant does not run in simple cycle: G3 is in service whenever G1 or G2 is.";
const REASON_WITHOUT_G1: &str = "G2 is not operated while G1 is out of service.";
const REASON_ALL_OUT: &str =
    "The resources of block 3 do not export while G1, G2 and G3 are out of service.";
/// The Real Power the user entered for G3 in the state "1x1 with G1".
const G3_MW_WITH_G1: f64 = 20.0;
const REFERENCE_G3_MW: &str = "Capability report CR-7, table 4: G3 with the heat of G1 alone";
/// Index of that change in `operatingConfigurations.changes`.
const G3_MW_CHANGE: usize = 3;

/// A change that de-selects the state with these units in service.
fn deselected(in_service: &[&str], out_of_service: &[&str], reason: &str) -> ConfigurationChange {
    ConfigurationChange {
        in_service: ids(in_service),
        out_of_service: ids(out_of_service),
        evaluated: false,
        reason: s(reason),
        real_power: Vec::new(),
    }
}

fn unit_ref(id: &str) -> NodeRef {
    node_ref(id, &id.to_uppercase())
}

/// The relevant units `R` of the elements of the sample.
#[derive(Clone, Copy)]
enum Relevant {
    /// `R` = {G1}: the elements of 11G1 and 11T1.
    G1,
    /// `R` = {G2}: the elements of 11T2A, by the units of their override.
    G2,
    /// `R` = {G3, PV1, BESS1}, with G3 behind: the elements of 11G3, whose
    /// cell has an option with a calculated voltage (the zone of T3).
    G3Zone,
    /// `R` = all five units: the relays of the export lines.
    Plant,
    /// `R` = {PV1}: the elements of 51PV.
    Pv1,
}

/// The configurations of an element with these relevant units, in the
/// order of architecture 7, item 8.
fn configurations(of: Relevant) -> Vec<ConfigurationSummary> {
    let summary =
        |id: &str, name: &str, in_service: &[&str], also: &[(&str, &str)]| ConfigurationSummary {
            id: s(id),
            name: s(name),
            in_service: in_service.iter().map(|id| unit_ref(id)).collect(),
            also_stands_for: also
                .iter()
                .map(|(id, name)| ConfigurationRef {
                    id: s(id),
                    name: s(name),
                })
                .collect(),
        };
    const WITH_G1: (&str, &str) = ("g1+g3", "1x1 with G1");
    const ALL_THREE: (&str, &str) = ("g1+g2+g3", "2x1");
    const WITH_G1_AND_RESOURCES: (&str, &str) =
        ("g1+g3+pv1+bess1", "1x1 with G1; Asynchronous resources");
    const ALL: (&str, &str) = ("g1+g2+g3+pv1+bess1", "2x1; Asynchronous resources");
    match of {
        // G1 is in service in both evaluated states at its Real Power
        // basis: one configuration, under the first state.
        Relevant::G1 => vec![summary(WITH_G1.0, WITH_G1.1, &["g1"], &[ALL_THREE])],
        // G2 is in service in "2x1" alone.
        Relevant::G2 => vec![summary(ALL_THREE.0, ALL_THREE.1, &["g2"], &[])],
        // G3 at 20 MW and at its Real Power basis are not merged; with
        // equal units of R the order of the states decides.
        Relevant::G3Zone => vec![
            summary(
                WITH_G1_AND_RESOURCES.0,
                WITH_G1_AND_RESOURCES.1,
                &["g3", "pv1", "bess1"],
                &[],
            ),
            summary(ALL.0, ALL.1, &["g3", "pv1", "bess1"], &[]),
            summary(WITH_G1.0, WITH_G1.1, &["g3"], &[]),
            summary(ALL_THREE.0, ALL_THREE.1, &["g3"], &[]),
        ],
        // Five, four, three and two units in service.
        Relevant::Plant => vec![
            summary(ALL.0, ALL.1, &["g1", "g2", "g3", "pv1", "bess1"], &[]),
            summary(
                WITH_G1_AND_RESOURCES.0,
                WITH_G1_AND_RESOURCES.1,
                &["g1", "g3", "pv1", "bess1"],
                &[],
            ),
            summary(ALL_THREE.0, ALL_THREE.1, &["g1", "g2", "g3"], &[]),
            summary(WITH_G1.0, WITH_G1.1, &["g1", "g3"], &[]),
        ],
        // The group of the resources alone is relevant; its state out of
        // service has no unit behind the element.
        Relevant::Pv1 => vec![summary(
            "pv1+bess1",
            "Asynchronous resources",
            &["pv1"],
            &[],
        )],
    }
}

/// The units behind (`B`) and the relevant units (`R`) of the elements of
/// the sample, each pair with the configurations the sample shows for it.
/// The sample was worked out by hand; the test of the generating code holds
/// the two against each other.
pub fn sample_configurations() -> Vec<(
    Vec<&'static str>,
    Vec<&'static str>,
    Vec<ConfigurationSummary>,
)> {
    let plant = vec!["g1", "g2", "g3", "pv1", "bess1"];
    vec![
        (vec!["g1"], vec!["g1"], configurations(Relevant::G1)),
        (vec!["g2"], vec!["g2"], configurations(Relevant::G2)),
        (
            vec!["g3"],
            vec!["g3", "pv1", "bess1"],
            configurations(Relevant::G3Zone),
        ),
        (plant.clone(), plant, configurations(Relevant::Plant)),
        (vec!["pv1"], vec!["pv1"], configurations(Relevant::Pv1)),
    ]
}

/// The configurations of an element and, where one of them holds G3 in
/// the state "1x1 with G1", the Real Power the user entered for it there
/// as an input of the result (architecture 7, item 6).
fn configured(element: &mut ElementResult, of: Relevant) {
    element.configurations = configurations(of);
    if matches!(of, Relevant::G3Zone | Relevant::Plant) {
        element.inputs.push(InputValue {
            name: s("Real Power of G3 in 1x1 with G1"),
            symbol: s("MW_c"),
            value: mw(G3_MW_WITH_G1),
            at: Some(at_project_field(&format!(
                "operatingConfigurations.changes[{G3_MW_CHANGE}].realPower[0].mw"
            ))),
            source_name: s("G3"),
            reference: s(REFERENCE_G3_MW),
        });
    }
}

/// The whole list of the configurations of the station, as the evaluation
/// returns it (architecture 7, item 16).
fn configuration_basis() -> ConfigurationBasis {
    let full = |unit: &str| StateRealPower {
        unit: unit_ref(unit),
        mw: Some(mw(match unit {
            "g1" => 710.0,
            "g2" => 225.0,
            _ => 32.0,
        })),
        entered: false,
        reference: String::new(),
    };
    let state =
        |id: &str, name: &str, in_service: &[&str], reason: Option<&str>| ConfigurationState {
            id: s(id),
            name: s(name),
            in_service: in_service.iter().map(|id| unit_ref(id)).collect(),
            evaluated: reason.is_none(),
            reason: s(reason.unwrap_or_default()),
            real_power: (in_service.iter())
                .filter(|unit| unit.starts_with('g'))
                .map(|unit| full(unit))
                .collect(),
        };
    let mut with_g1 = state("g1+g3", "1x1 with G1", &["g1", "g3"], None);
    with_g1.real_power[1] = StateRealPower {
        unit: unit_ref("g3"),
        mw: Some(mw(G3_MW_WITH_G1)),
        entered: true,
        reference: s(REFERENCE_G3_MW),
    };
    ConfigurationBasis {
        dependences: vec![DependenceSummary {
            unit: unit_ref("g3"),
            runs_only_with: vec![unit_ref("g1"), unit_ref("g2")],
        }],
        groups: vec![
            ConfigurationGroup {
                units: vec![unit_ref("g1"), unit_ref("g2"), unit_ref("g3")],
                states: vec![
                    state("g1", "Simple cycle G1", &["g1"], Some(REASON_SIMPLE_CYCLE)),
                    state("g2", "Simple cycle G2", &["g2"], Some(REASON_SIMPLE_CYCLE)),
                    state(
                        "g1+g2",
                        "Simple cycle G1 + G2",
                        &["g1", "g2"],
                        Some(REASON_SIMPLE_CYCLE),
                    ),
                    with_g1,
                    state(
                        "g2+g3",
                        "1x1 with G2",
                        &["g2", "g3"],
                        Some(REASON_WITHOUT_G1),
                    ),
                    state("g1+g2+g3", "2x1", &["g1", "g2", "g3"], None),
                    state(
                        "out:g1+g2+g3",
                        "G1 + G2 + G3 out of service",
                        &[],
                        Some(REASON_ALL_OUT),
                    ),
                ],
            },
            ConfigurationGroup {
                units: vec![unit_ref("pv1"), unit_ref("bess1")],
                states: vec![
                    state(
                        "pv1+bess1",
                        "Asynchronous resources",
                        &["pv1", "bess1"],
                        None,
                    ),
                    state(
                        "out:pv1+bess1",
                        "Asynchronous resources out of service",
                        &[],
                        None,
                    ),
                ],
            },
        ],
    }
}

/// The reference of the entry `configurations` of the record: every
/// de-selected state with its name and its reason, then the applied Real
/// Power with the name of the state, the name of the unit and its
/// reference, in the order of the items of the state of the entry.
pub fn configurations_reference() -> String {
    [
        format!("Simple cycle G1: {REASON_SIMPLE_CYCLE}"),
        format!("Simple cycle G2: {REASON_SIMPLE_CYCLE}"),
        format!("Simple cycle G1 + G2: {REASON_SIMPLE_CYCLE}"),
        format!("1x1 with G2: {REASON_WITHOUT_G1}"),
        format!("G1 + G2 + G3 out of service: {REASON_ALL_OUT}"),
        format!("1x1 with G1, G3: {REFERENCE_G3_MW}"),
    ]
    .join("; ")
}

/// The outcomes of an option get the id and the name of the configurations
/// of their element, in their order. An option of an element for which no
/// configuration is evaluated is evaluated once and holds no outcome per
/// configuration (architecture 7, item 12).
fn name_outcomes(element: &mut ElementResult) {
    for option in &mut element.options {
        if option.configurations.is_empty() {
            continue;
        }
        if element.configurations.is_empty() {
            option.configurations.clear();
            option.governing_configuration_id = None;
            continue;
        }
        assert_eq!(
            option.configurations.len(),
            element.configurations.len(),
            "{}, Option {}: one outcome for each configuration",
            element.element_id,
            option.option
        );
        for (outcome, configuration) in option
            .configurations
            .iter_mut()
            .zip(&element.configurations)
        {
            outcome.configuration_id = configuration.id.clone();
            outcome.configuration_name = configuration.name.clone();
        }
        option.governing_configuration_id = (option.configurations.iter())
            .find(|outcome| outcome.governing)
            .map(|outcome| outcome.configuration_id.clone());
    }
}

/// The mark of the available option that allows the most (architecture
/// 10.3): the largest margin, among equal margins the higher precision
/// rank, then the later in the order of the options.
fn mark_least_restrictive(element: &mut ElementResult) {
    let mut most: Option<(usize, f64, u8)> = None;
    for (index, option) in element.options.iter().enumerate() {
        if option.availability != Availability::Available {
            continue;
        }
        let Some(margin) = option.margin_percent.as_ref().map(|margin| margin.value) else {
            continue;
        };
        let rank = option.precision_rank;
        let allows_more = most.is_none_or(|(_, largest, ranked)| {
            margin > largest || (margin == largest && rank >= ranked)
        });
        if allows_more {
            most = Some((index, margin, rank));
        }
    }
    if let Some((index, _, _)) = most {
        element.options[index].least_restrictive = true;
    }
}

/// The element results of the sample, in file order, without their basis.
fn sample_elements() -> Vec<ElementResult> {
    use Direction::{NonDirectional, TowardGeneration, TowardTransmission};
    use FunctionCode as F;

    // ---- Equipment --------------------------------------------------------
    let g1 = || sync_unit(("g1", "G1"), 903.0, 0.85, 22.0, 700.0, Some(710.0));
    // A field-forcing result is entered on G2 alone. No element uses it:
    // those of 11G2 are not supported, and those of 11T2A are evaluated
    // without a split, where no simulation result is used (architecture
    // 8.7, rule 3, and 16.4, rule 8).
    let g2 = || SyncUnitSummary {
        has_simulation: true,
        ..sync_unit(("g2", "G2"), 250.0, 0.9, 18.0, 225.0, None)
    };
    let g3 = || sync_unit(("g3", "G3"), 40.0, 0.8, 13.8, 32.0, None);
    let pv1 = || AsyncUnitSummary {
        has_capability_curve: true,
        ..async_unit(("pv1", "PV1"), 2.5, 20, 0.95, 0.6)
    };
    let bess1 = || AsyncUnitSummary {
        // As reported to the Transmission Planner: equal to the nameplate.
        reported_mva: Some(mva(20.0)),
        ..async_unit(("bess1", "BESS1"), 2.0, 10, 0.95, 0.6)
    };
    let t1 = transformer(
        ("t1", "T1"),
        TransformerRole::Gsu,
        ("lv", "hv"),
        (22.0, 346.5),
        "DETC on hv, in service 346.5 kV",
        ImpedanceUsed {
            // Beyond the 500 MVA end of the curve: the end value is held.
            lookup_mva: Some(mva(903.0)),
            out_of_range: true,
            ..impedance(
                "hv-lv",
                903.0,
                0.00233,
                0.12138,
                ImpedanceSource::TypicalXOverR,
            )
        },
    );
    let t3 = |pair: &str, low_kv: f64, source: ImpedanceSource| {
        let resistance = if source == ImpedanceSource::PureReactance {
            0.0
        } else {
            0.004
        };
        transformer(
            ("t3", "T3"),
            TransformerRole::Gsu,
            (pair.split('-').nth(1).unwrap_or("lv"), "hv"),
            (low_kv, 345.0),
            "No tap changer entered",
            impedance(pair, 120.0, resistance, 0.1, source),
        )
    };
    let vt_g1 = input("vy", "VY", ("vt-g1", "VT-G1"), "24000:120 wye", "200");
    let vt_hv = InputUse {
        // Installed 3000:1; programmed for a secondary of 120 V.
        mismatch: true,
        ..input("vy", "VY", ("vt-hv", "VT-HV"), "345000:115 wye", "2875")
    };
    let to_grid = |first: &[(&str, &str)]| {
        let mut path = refs(first);
        path.extend(refs(&[("hv", "345 kV"), ("l1", "L1"), ("grid", "GRID")]));
        path
    };
    let plant = || {
        with_c1(generation(
            GenerationType::Hybrid,
            vec![g1(), g2(), g3()],
            vec![pv1(), bess1()],
        ))
    };

    // ---- Voltages and criteria that several elements share ----------------
    let hv_bus = (NominalSource::Bus, ("hv", "345 kV"));
    let sc_g1 = load(816.5, 1324.0);
    let v_g1_a = nominal_voltage(
        VoltageKind::TurnsRatio,
        0.95,
        345.0,
        hv_bus,
        Some((22.0 / 346.5, "t1")),
    );
    let v_g1_b = VoltageBasis {
        per_unit: Some(pu(0.99961)),
        nominal_kv: Some(kv(345.0)),
        nominal_source: Some(NominalSource::Bus),
        nominal_source_node: Some(node_ref("hv", "345 kV")),
        ratio_product: Some(number(22.0 / 346.5)),
        ratio_transformer_ids: ids(&["t1"]),
        method: Some(VoltageMethod::ExactClosedForm),
        iterations: Some(0),
        ..voltage(
            VoltageKind::CalculatedTwoWinding,
            Some(21.896),
            "Calculated at the generator bus for 0.85 pu at the high-voltage terminals of T1",
        )
    };
    let voltage_step = |method: &str, keys: &[&str], result: f64| {
        CalcStep {
        symbol: s("V_gen"),
        description: s("Generator bus voltage for 0.85 pu at the high-voltage terminals of the GSU transformer"),
        formula: s(method),
        substitution: s("0.85 pu x 345.000 kV, flow of the zone through the transformer impedance"),
        result: kv(result).text,
        value: Some(result),
        angle_deg: Some(4.21),
        unit: Some(Unit::Kv),
        reference: s("Table 1, Options 1b, 2b, 7b, 8b and 9b; design rules, section 8.5"),
        basis: keys.iter().map(|key| format!("assumption:{key}")).collect(),
    }
    };
    let two_winding_keys = [
        "nominal-voltage-is-system-nominal",
        "calculated-voltage-per-unit-convention",
        "calculated-voltage-flow-of-the-zone",
        "closed-form-calculated-voltage",
        "typical-x-over-r-curve",
    ];
    // An option of G1 with the calculated voltage: the voltage step first.
    let with_voltage_step = |mut option: OptionResult| {
        option.steps.insert(
            0,
            voltage_step(
                "closed form of the design rules, section 8.5",
                &two_winding_keys,
                21.896,
            ),
        );
        option.configurations[0].in_service_through_transformer = ids(&["g1"]);
        option.configurations[0].transformer_flows = vec![TransformerFlow {
            transformer: node_ref("t1", "T1"),
            mw: mw(710.0),
            mvar: mvar(1151.3),
        }];
        option
    };
    let not_simulated = |id: &str, place: &Place, element: &str| OptionResult {
        missing: vec![missing(
            at_element(place.id, element, "simulations"),
            MissingKind::Value,
            "simulation result: Reactive Power and coincident voltage",
            place.name,
            "Enter a simulation result of field forcing to evaluate the option.",
            &[id],
            false,
        )],
        ..option(
            id,
            Availability::MissingInputs,
            "No simulation result is entered for the element.",
        )
    };
    // The current options of a cell of G1: "a" and "b" calculated, "c" not.
    let g1_current = |family: &str, place: &Place, element: &str, setting: f64, ratio: f64| {
        let (a, b, c) = (
            format!("{family}a"),
            format!("{family}b"),
            format!("{family}c"),
        );
        vec![
            calculated(
                &a,
                &["g1"],
                v_g1_a.clone(),
                Some(sc_g1.clone()),
                min_pickup(43156.0, ratio),
                "pickup",
                above(setting, 43156.0),
            ),
            with_voltage_step(calculated(
                &b,
                &["g1"],
                v_g1_b.clone(),
                Some(sc_g1.clone()),
                min_pickup(41015.0, ratio),
                "pickup",
                above(setting, 41015.0),
            )),
            not_simulated(&c, place, element),
        ]
    };

    let mut elements = Vec::new();

    // ---- 11G1: neutral side of G1 -----------------------------------------
    let rg1 = Place {
        id: "rg1",
        name: "11G1",
        kind: DeviceKind::Relay,
        derivation: Derivation {
            current_inputs: vec![reference_input(input("in", "IN", ("ct-g1n", "CT-G1N"), "25000:5 wye", "25000:5"))],
            voltage_input: Some(vt_g1.clone()),
            cut_device_ids: ids(&["ct-g1n"]),
            split: Some(SplitOutcome::Split),
            behind_node_ids: ids(&["g1"]),
            grid_node_ids: ids(&["grid"]),
            relay_location_node_ids: ids(&["t1", "g1", "uat1"]),
            location_class: Some(LocationClass::GeneratorSide),
            generation_type: Some(GenerationType::Synchronous),
            zone_unit_ids: ids(&["g1"]),
            application_rule: Some(8),
            simulation_location: Some(SimulationLocation::GeneratorBus),
            nominal_kv: Some(kv(22.0)),
            nominal_source: Some(node_ref("g1", "G1")),
            path_to_grid: to_grid(&[("t1", "T1")]),
            transformers: vec![t1.clone()],
            description: s("The neutral-side current transformer CT-G1N measures unit G1 alone. G1 reaches the grid through GSU transformer T1: generator side, synchronous, row 8 of the application table."),
        },
        application: Some(Application::SyncGenerator),
        generation: Some(generation(GenerationType::Synchronous, vec![g1()], Vec::new())),
    };

    // 21P: written out in full.
    let mut e = rg1.element(
        "g1-21",
        "21P",
        F::Distance,
        TowardTransmission,
        Status::Compliant,
        StatusCode::MeetsOption,
    );
    let reach_at_load = 6.256;
    let characteristic =
        |orientation: CharacteristicOrientation, reach: f64| CharacteristicOutcome {
            operating_intervals: vec![ReachInterval {
                from: ohm_sec(0.0),
                to: ohm_sec(reach),
            }],
            reach_at_load_angle: Some(ohm_sec(reach)),
            orientation: Some(orientation),
            clearance_percent: None,
            limiting_time_s: None,
            limiting_current: None,
            capability_arithmetic: None,
            capability_vector: None,
            text: format!(
                "Operates on the load-angle ray from 0.000 ohm sec to {}.",
                ohm_sec(reach).text
            ),
        };
    let mut o1a = calculated(
        "1a",
        &["g1"],
        v_g1_a.clone(),
        Some(sc_g1.clone()),
        max_impedance(0.2784, 25.0, &sc_g1, 85.0),
        "reach",
        10.1,
    );
    o1a.characteristic = Some(characteristic(
        CharacteristicOrientation::AsEntered,
        reach_at_load,
    ));
    let mut o1b = with_voltage_step(calculated(
        "1b",
        &["g1"],
        v_g1_b.clone(),
        Some(sc_g1.clone()),
        max_impedance(0.3082, 25.0, &sc_g1, 85.0),
        "reach",
        18.8,
    ));
    o1b.characteristic = Some(characteristic(
        CharacteristicOrientation::AsEntered,
        reach_at_load,
    ));
    o1b.governing = true;
    o1b.notes = vec![s(
        "The exact solution of the voltage equations is used; no iteration is needed.",
    )];
    e.options = vec![o1a, o1b, not_simulated("1c", &rg1, "g1-21")];
    e.governing_option = Some(s("1b"));
    e.governing_basis = Some(GoverningBasis::LargestMargin);
    e.options_met = ids(&["1a", "1b"]);
    configured(&mut e, Relevant::G1);
    e.missing = e.options[2].missing.clone();
    e.inputs = vec![
        InputValue {
            name: s("GSU nameplate impedance"),
            symbol: s("Z_T"),
            value: percent(12.14),
            at: Some(at_node("t1", "component.impedance.entry.zPercent")),
            source_name: s("T1"),
            reference: s("Nameplate; resistance from the typical X/R of cooling class OFAF"),
        },
        InputValue {
            name: s("Real Power basis"),
            symbol: s("P"),
            value: mw(710.0),
            at: Some(at_node("g1", "component.electedMw")),
            source_name: s("G1"),
            reference: s("MOD-025 test report 2024, 2024-08-14"),
        },
        InputValue {
            name: s("Maximum torque angle"),
            symbol: s("MTA"),
            value: deg(85.0),
            at: Some(at_element("rg1", "g1-21", "function.mtaDeg")),
            source_name: s("21P"),
            reference: s("SS-11G1 rev 2"),
        },
    ];
    let mut reach = setting(
        &rg1,
        "g1-21",
        "reach",
        "Forward reach",
        "7.000 ohm sec at 85.00 deg",
        ohm_sec(7.0),
        ohm_pri(0.28),
    );
    reach.angle_deg = Some(deg(85.0));
    reach.steps = vec![CalcStep {
        symbol: s("Z_pri"),
        description: s("Reach in primary ohms"),
        formula: s("Z_sec x VTR / CTR"),
        substitution: s("7.000 ohm sec x 200 / 5000"),
        result: ohm_pri(0.28).text,
        value: Some(0.28),
        angle_deg: Some(85.0),
        unit: Some(Unit::OhmPrimary),
        reference: s("Design rules, section 11.2"),
        basis: Vec::new(),
    }];
    let mut offset = setting(
        &rg1,
        "g1-21",
        "offset",
        "Offset",
        "0.000 ohm sec",
        ohm_sec(0.0),
        ohm_pri(0.0),
    );
    offset.role = SettingRole::Supporting;
    let mut delay = setting(
        &rg1,
        "g1-21",
        "timeDelayS",
        "Time delay",
        "0.500 s",
        seconds(0.5),
        seconds(0.5),
    );
    delay.role = SettingRole::Informational;
    e.settings = vec![reach, offset, delay];
    e.rx_plot = Some(RxPlot {
        secondary_per_primary: Some(25.0),
        shapes: vec![
            shape(
                "characteristic",
                RxRole::Characteristic,
                None,
                true,
                &[(0.0, 0.0), (0.139, 0.128), (0.024, 0.279), (-0.115, 0.151)],
            ),
            shape(
                "operating-region",
                RxRole::OperatingRegion,
                None,
                true,
                &[(0.0, 0.0), (0.1, 0.12), (0.024, 0.279), (-0.06, 0.15)],
            ),
            shape(
                "blinder-right",
                RxRole::Blinder,
                None,
                false,
                &[(0.12, -0.1), (0.15, 0.3)],
            ),
            shape(
                "load-encroachment",
                RxRole::LoadEncroachment,
                None,
                false,
                &[(0.3, 0.17), (0.0, 0.0), (0.3, -0.17)],
            ),
            shape(
                "limit:1b",
                RxRole::Limit,
                Some("1b"),
                false,
                &[(0.1618, 0.2623)],
            ),
            shape(
                "mta",
                RxRole::MtaLine,
                None,
                false,
                &[(0.0, 0.0), (0.0244, 0.2789)],
            ),
            RxShape {
                open_ended: true,
                ..shape(
                    "load-ray",
                    RxRole::LoadRay,
                    None,
                    false,
                    &[(0.0, 0.0), (0.21, 0.3405)],
                )
            },
        ],
        load_points: vec![
            RxLoadPoint {
                option: s("1a"),
                configuration_id: s("g1+g3"),
                r: 0.1461,
                x: 0.2370,
                operates: false,
                governing: false,
            },
            RxLoadPoint {
                option: s("1b"),
                configuration_id: s("g1+g3"),
                r: 0.1618,
                x: 0.2623,
                operates: false,
                governing: true,
            },
        ],
    });
    elements.push(e);

    // 21B: not enabled, listed only.
    let mut e = rg1.element(
        "g1-21b",
        "21B",
        F::Distance,
        TowardTransmission,
        Status::NotApplicable,
        StatusCode::ElementDisabled,
    );
    e.enabled = false;
    e.derivation = None;
    e.application = None;
    e.generation = None;
    elements.push(e);

    // 51V: voltage-restrained, passes on the pickup and fails at the voltage
    // of the option, which the choice of the study compares.
    let mut e = rg1.element(
        "g1-51v",
        "51V",
        F::VoltageRestrained,
        NonDirectional,
        Status::NonCompliant,
        StatusCode::MeetsNoOption,
    );
    let restraint = |limit: f64, volts_pu: f64, multiplier: f64| RestraintOutcome {
        deciding: RestraintEvaluation::AtCalculatedVoltage,
        full_restraint_kv: Some(kv(22.0)),
        restraint_voltage_pu: Some(pu(volts_pu)),
        restraint_multiplier: Some(number(multiplier)),
        effective_pickup: Some(amps(43500.0 * multiplier)),
        pass_at_full_voltage: Some(43500.0 > limit),
        pass_at_calculated_voltage: Some(43500.0 * multiplier > limit),
        margin_at_full_voltage: Some(margin(above(43500.0, limit))),
        margin_at_calculated_voltage: Some(margin(above(43500.0 * multiplier, limit))),
    };
    let restrained = |mut option: OptionResult, outcome: RestraintOutcome| {
        for configuration in &mut option.configurations {
            configuration.restraint = Some(outcome.clone());
        }
        for step in &mut option.steps {
            step.basis.push(s("choice:restrained-overcurrent-voltage"));
            step.basis
                .push(s("assumption:restraint-multiplier-from-points"));
        }
        option.restraint = Some(outcome);
        option
    };
    let mut options = g1_current("2", &rg1, "g1-51v", 43500.0 * 0.9, 5000.0);
    let second = options.remove(1);
    let first = options.remove(0);
    let first = restrained(first, restraint(43156.0, 0.9459, 0.9));
    let mut second = restrained(second, restraint(41015.0, 0.99527, 0.94));
    // The margin that decides is that of the effective pickup.
    second.margin_percent = Some(margin(above(43500.0 * 0.94, 41015.0)));
    for configuration in &mut second.configurations {
        configuration.margin_percent = second.margin_percent.clone();
    }
    second.governing = true;
    e.options = vec![first, second, options.remove(0)];
    e.governing_option = Some(s("2b"));
    e.governing_basis = Some(GoverningBasis::SmallestShortfall);
    configured(&mut e, Relevant::G1);
    e.missing = e.options[2].missing.clone();
    let mut full_restraint = setting(
        &rg1,
        "g1-51v",
        "fullRestraintVoltage",
        "Voltage of full restraint",
        "63.51 V sec L-N",
        q(63.51, Unit::VSecondaryLineToNeutral, "63.51 V sec L-N"),
        kv(22.0),
    );
    full_restraint.role = SettingRole::Supporting;
    e.settings = vec![pickup(&rg1, "g1-51v", 43500.0, 5000.0), full_restraint];
    e.diagnostics = vec![note(
        Severity::Warning,
        DiagnosticCode::ChoiceChangesOutcome,
        "Options 2a and 2b of 51V are met by the pickup setting and not by the effective pickup at the voltage of the option.",
        at_project_field("study.restraintEvaluation"),
    )];
    e.tcc_plot = Some(TccPlot {
        series: vec![
            series(
                "g1-51v:nominal",
                "51V",
                TccRole::Nominal,
                Some("g1-51v"),
                None,
                &[(43500.0, 100.0), (87000.0, 4.2)],
            ),
            series(
                "g1-51v:2b",
                "51V at the voltage of Option 2b",
                TccRole::AtOptionVoltage,
                Some("g1-51v"),
                Some("2b"),
                &[(40890.0, 100.0), (81780.0, 4.2)],
            ),
        ],
        markers: vec![
            marker("Pickup", TccMarkerRole::Pickup, None, 43500.0, None),
            marker("2b limit", TccMarkerRole::Limit, Some("2b"), 41015.0, None),
        ],
    });
    elements.push(e);

    // 51C: voltage-controlled, Option 3.
    let mut e = rg1.element(
        "g1-51c",
        "51C",
        F::VoltageControlled,
        NonDirectional,
        Status::Compliant,
        StatusCode::MeetsOption,
    );
    let v_g1_full = nominal_voltage(
        VoltageKind::TurnsRatio,
        1.0,
        345.0,
        hv_bus,
        Some((22.0 / 346.5, "t1")),
    );
    let control_limit = limit(
        LimitKind::MaxVoltage,
        Some(kv(16.429)),
        Some(q(82.14, Unit::VSecondaryLineToLine, "82.14 V sec L-L")),
        "The voltage control setting must be below 75 % of the generator bus voltage, 16.429 kV.",
    );
    let mut o3 = calculated(
        "3",
        &["g1"],
        v_g1_full,
        None,
        control_limit,
        "controlVoltage",
        2.6,
    );
    o3.governing = true;
    e.options = vec![o3];
    e.governing_option = Some(s("3"));
    e.governing_basis = Some(GoverningBasis::LargestMargin);
    e.options_met = ids(&["3"]);
    configured(&mut e, Relevant::G1);
    e.settings = vec![setting(
        &rg1,
        "g1-51c",
        "controlVoltage",
        "Control voltage",
        "80.00 V sec L-L",
        q(80.0, Unit::VSecondaryLineToLine, "80.00 V sec L-L"),
        kv(16.0),
    )];
    elements.push(e);

    // 51OL: Exclusion 6, checked and found to hold.
    let mut e = rg1.element(
        "g1-51ol",
        "51OL",
        F::TimeOvercurrent,
        NonDirectional,
        Status::Excluded,
        StatusCode::Exclusion6,
    );
    e.exclusion = Some(claim(
        6,
        "Stator overload protection coordinated with the short-time capability of G1.",
        "SS-11G1 rev 2, sheet 8",
        ExclusionCheck::Verified,
        "Operates from 28130 A, at least 115 % of the rated armature current (27253 A), and in 7.420 s at 218 % (51662 A), at least 7 s.",
        true,
    ));
    e.options = g1_current("2", &rg1, "g1-51ol", 29000.0, 5000.0);
    configured(&mut e, Relevant::G1);
    e.settings = vec![pickup(&rg1, "g1-51ol", 29000.0, 5000.0)];
    elements.push(e);

    // 50IE and 50SU: Exclusions 2 and 1, claimed and not checkable.
    let mut e = rg1.element(
        "g1-50ie",
        "50IE",
        F::Instantaneous,
        NonDirectional,
        Status::Excluded,
        StatusCode::Exclusion2,
    );
    e.options = g1_current("2", &rg1, "g1-50ie", 12000.0, 5000.0);
    configured(&mut e, Relevant::G1);
    e.settings = vec![pickup(&rg1, "g1-50ie", 12000.0, 5000.0)];
    elements.push(claimed(
        e,
        2,
        "Armed only while the generator breaker is open (inadvertent energization).",
        "Logic diagram LD-11G1 rev 1, sheet 3",
    ));

    // 67G: directional toward the generating unit.
    elements.push(rg1.element(
        "g1-67",
        "67G",
        F::DirectionalTimeOvercurrent,
        TowardGeneration,
        Status::NotApplicable,
        StatusCode::DirectionalTowardGeneration,
    ));

    // 46Q: stated not load-responsive; the tool shows what it would be.
    let mut e = rg1.element(
        "g1-46",
        "46Q",
        F::TimeOvercurrent,
        NonDirectional,
        Status::NotApplicable,
        StatusCode::NotSubjectByStatement,
    );
    e.options = g1_current("2", &rg1, "g1-46", 48500.0, 5000.0);
    configured(&mut e, Relevant::G1);
    e.options_met = ids(&["2a", "2b"]);
    e.settings = vec![pickup(&rg1, "g1-46", 48500.0, 5000.0)];
    e.override_result = Some(determination_result(
        OverrideKind::NotSubject,
        Some(StatementType::NotLoadResponsive),
        Vec::new(),
        without(
            Status::Compliant,
            StatusCode::MeetsOption,
            Some(Application::SyncGenerator),
            Some(("2b", above(48500.0, 41015.0))),
            &[],
            &[],
        ),
        "The element operates on negative-sequence current only.",
        "SS-11G1 rev 2, sheet 9",
    ));
    elements.push(e);

    let mut e = rg1.element(
        "g1-50su",
        "50SU",
        F::Instantaneous,
        NonDirectional,
        Status::Excluded,
        StatusCode::Exclusion1,
    );
    e.options = g1_current("2", &rg1, "g1-50su", 10000.0, 5000.0);
    configured(&mut e, Relevant::G1);
    e.settings = vec![pickup(&rg1, "g1-50su", 10000.0, 5000.0)];
    elements.push(claimed(
        e,
        1,
        "In service only during start-up, below 5 % of rated speed.",
        "Logic diagram LD-11G1 rev 1, sheet 4",
    ));

    // ---- 11T1: low-voltage terminals of GSU transformer T1 ----------------
    let rt1 = Place {
        id: "rt1",
        name: "11T1",
        kind: DeviceKind::Relay,
        derivation: Derivation {
            current_inputs: vec![InputUse {
                mismatch: true,
                ..reference_input(input("iw1", "IW1", ("ct-t1", "CT-T1"), "30000:5 wye", "25000:5"))
            }],
            cut_device_ids: ids(&["ct-t1"]),
            behind_node_ids: ids(&["g1", "uat1"]),
            relay_location_node_ids: ids(&["t1"]),
            application_rule: Some(9),
            description: s("CT-T1 carries everything that enters GSU transformer T1: unit G1 with UAT1 tapped between them. Generator side, synchronous, row 9 of the application table."),
            ..rg1.derivation.clone()
        },
        application: Some(Application::GsuSync),
        generation: rg1.generation.clone(),
    };
    let first_of_rt1 = elements.len();

    // 21T: a self-contained override; the tool alone finds it non-compliant.
    let mut e = rt1.element(
        "t1-21",
        "21T",
        F::Distance,
        TowardTransmission,
        Status::Compliant,
        StatusCode::MeetsOption,
    );
    let entered = load(816.5, 1180.0);
    let mut o7a = calculated(
        "7a",
        &["g1"],
        voltage(
            VoltageKind::EnteredByUser,
            Some(21.3),
            "V as entered by the user",
        ),
        Some(entered.clone()),
        max_impedance(0.3162, 30.0, &entered, 85.0),
        "reach",
        3.8,
    );
    o7a.entered_criterion = true;
    o7a.elected = true;
    o7a.governing = true;
    o7a.steps[0].description =
        s("S_c as entered by the user, margin of Table 1 included; V as entered by the user.");
    o7a.characteristic = Some(characteristic(CharacteristicOrientation::AsEntered, 9.122));
    let named = "The override names Option 7a: this option alone decides.";
    e.options = vec![
        o7a,
        option("7b", Availability::NotAvailable, named),
        option("7c", Availability::NotAvailable, named),
    ];
    e.governing_option = Some(s("7a"));
    e.governing_basis = Some(GoverningBasis::Elected);
    e.options_met = ids(&["7a"]);
    e.elected_option = Some(s("7a"));
    configured(&mut e, Relevant::G1);
    let mut reach = setting(
        &rt1,
        "t1-21",
        "reach",
        "Forward reach",
        "10.500 ohm sec at 85.00 deg",
        ohm_sec(10.5),
        ohm_pri(0.35),
    );
    reach.angle_deg = Some(deg(85.0));
    e.settings = vec![reach];
    e.override_result = Some(OverrideResult {
        self_contained: true,
        ..determination_result(
            OverrideKind::Calculation,
            None,
            vec![
                field(OverrideField::Application, "gsuSync", Some("gsuSync"), None),
                field(OverrideField::Option, "7a", Some("7b"), None),
                field(
                    OverrideField::Load,
                    "816.50 MW + j1180.00 Mvar (1434.90 MVA)",
                    Some("816.50 MW + j1324.00 Mvar (1555.50 MVA)"),
                    Some(1434.9 / 1555.5),
                ),
                field(
                    OverrideField::VoltageKv,
                    "21.300 kV",
                    Some("20.810 kV"),
                    Some(21.3 / 20.81),
                ),
            ],
            without(
                Status::NonCompliant,
                StatusCode::MeetsNoOption,
                Some(Application::GsuSync),
                Some(("7b", -1.5)),
                &[],
                &[],
            ),
            REASON_T1_21,
            "Dynamic study DS-12, section 4",
        )
    });
    e.diagnostics = vec![
        note(Severity::Warning, DiagnosticCode::OverrideLessRestrictive, "The criterion entered for 21T, 1434.90 MVA, is smaller than the criterion the tool derives, 1555.50 MVA.", at_element("rt1", "t1-21", "elementOverride.load")),
        note(Severity::Warning, DiagnosticCode::OverrideLessRestrictive, "The voltage entered for 21T, 21.300 kV, is higher than the voltage the tool derives, 20.810 kV.", at_element("rt1", "t1-21", "elementOverride.voltageKv")),
    ];
    elements.push(e);

    // 50FD: Exclusion 3; the supervised 21T is compliant by its override.
    let mut e = rt1.element(
        "t1-50fd",
        "50FD",
        F::Instantaneous,
        NonDirectional,
        Status::Excluded,
        StatusCode::Exclusion3,
    );
    e.options = g1_current("8", &rt1, "t1-50fd", 50000.0, 6000.0);
    // No verdict and no governing option (architecture 15, rule 6); the
    // options are calculated for information and both are met.
    e.options_met = ids(&["8a", "8b"]);
    configured(&mut e, Relevant::G1);
    e.settings = vec![pickup(&rt1, "t1-50fd", 50000.0, 6000.0)];
    e.exclusion = Some(ExclusionResult {
        supervised_element: Some(SupervisedElement {
            element_id: s("t1-21"),
            at: Some(at_element("rt1", "t1-21", "")),
            element_label: s("21T"),
            device_id: s("rt1"),
            device_name: s("11T1"),
            valid: true,
            status: Some(Status::Compliant),
            status_code: Some(StatusCode::MeetsOption),
        }),
        supervised_by_override: true,
        ..claim(
            3,
            "Fault detector that supervises 21T against a loss of potential.",
            "SS-11T1 rev 3, sheet 5",
            ExclusionCheck::Verified,
            &format!("The supervised element 21T is fed from the same current transformers and is compliant by the user's override: \"{REASON_T1_21}\""),
            true,
        )
    });
    e.diagnostics = vec![note(
        Severity::Info,
        DiagnosticCode::Exclusion3SupervisionNotVerified,
        "Exclusion 3 holds for 50FD. That it is employed only to supervise 21T rests on the justification.",
        at_element("rt1", "t1-50fd", "exclusion"),
    )];
    elements.push(e);

    // 51T: Option 8a elected and not met, although Option 8b is met.
    let mut e = rt1.element(
        "t1-51",
        "51T",
        F::TimeOvercurrent,
        NonDirectional,
        Status::NonCompliant,
        StatusCode::DoesNotMeetElectedOption,
    );
    e.options = g1_current("8", &rt1, "t1-51", 42000.0, 6000.0);
    e.options[0].elected = true;
    e.options[0].governing = true;
    e.options[2] = option("8c", Availability::InvalidInputs, "The simulation result of the element cannot be used: its initial Real Power, 650.00 MW, is below the Real Power basis, 710.00 MW.");
    e.governing_option = Some(s("8a"));
    e.governing_basis = Some(GoverningBasis::Elected);
    e.options_met = ids(&["8b"]);
    e.elected_option = Some(s("8a"));
    configured(&mut e, Relevant::G1);
    e.settings = vec![pickup(&rt1, "t1-51", 42000.0, 6000.0)];
    e.diagnostics = vec![
        note(Severity::Warning, DiagnosticCode::ElectedOptionNotMetOtherOptionMet, "51T does not meet the elected Option 8a and meets Option 8b.", at_element("rt1", "t1-51", "elementOverride.option")),
        note(Severity::Warning, DiagnosticCode::SimulationNotUsable, "The simulation result of 51T starts at 650.00 MW, below the Real Power basis of 710.00 MW.", at_element("rt1", "t1-51", "simulations[0].initialMw")),
    ];
    elements.push(e);

    // 67T: all three options calculated, the third from a simulation.
    let mut e = rt1.element(
        "t1-67",
        "67T",
        F::DirectionalInstantaneous,
        TowardTransmission,
        Status::Compliant,
        StatusCode::MeetsOption,
    );
    e.options = g1_current("9", &rt1, "t1-67", 48000.0, 6000.0);
    e.options[1].governing = true;
    let simulated = load(816.5, 1437.5);
    let mut o9c = calculated(
        "9c",
        &["g1"],
        VoltageBasis {
            nominal_source: Some(NominalSource::Simulation),
            simulation_reference: s("Dynamic study DS-12, 2025-11-03, case Summer peak"),
            ..voltage(
                VoltageKind::Simulated,
                Some(21.3),
                "Simulated at the generator bus during field forcing",
            )
        },
        Some(simulated),
        min_pickup(44812.0, 6000.0),
        "pickup",
        above(48000.0, 44812.0),
    );
    o9c.steps[0]
        .basis
        .push(s("assumption:simulation-at-real-power-basis"));
    e.options[2] = o9c;
    e.governing_option = Some(s("9b"));
    e.governing_basis = Some(GoverningBasis::LargestMargin);
    e.options_met = ids(&["9a", "9b", "9c"]);
    configured(&mut e, Relevant::G1);
    e.settings = vec![pickup(&rt1, "t1-67", 48000.0, 6000.0)];
    elements.push(e);

    let mut e = rt1.element(
        "t1-51lop",
        "51LOP",
        F::TimeOvercurrent,
        NonDirectional,
        Status::Excluded,
        StatusCode::Exclusion4,
    );
    e.options = g1_current("8", &rt1, "t1-51lop", 30000.0, 6000.0);
    configured(&mut e, Relevant::G1);
    e.settings = vec![pickup(&rt1, "t1-51lop", 30000.0, 6000.0)];
    elements.push(claimed(
        e,
        4,
        "Enabled only while the loss-of-potential logic blocks 21T.",
        "Logic diagram LD-11T1 rev 2, sheet 2",
    ));

    // Every element of 11T1 converts its settings through the mismatched
    // ratio of CT-T1, whose installed ratio nobody verified.
    for element in &mut elements[first_of_rt1..] {
        let id = element.element_id.clone();
        for converted in &mut element.settings {
            converted.ct_mismatch = true;
            // Programmed 25000:5, installed 30000:5.
            converted.programmed_primary = match &converted.actual_primary {
                Some(actual) if actual.unit == Unit::APrimary => {
                    Some(amps(actual.value * 5000.0 / 6000.0))
                }
                Some(actual) if actual.unit == Unit::OhmPrimary => {
                    Some(ohm_pri(actual.value * 6000.0 / 5000.0))
                }
                other => other.clone(),
            };
        }
        element.diagnostics.push(note(Severity::Warning, DiagnosticCode::CtRatioMismatch, "Input IW1 of 11T1 is programmed 25000:5 and CT-T1 is installed 30000:5. The installed ratio is used.", at_node("rt1", "component.inputs[0].config.ctPrimaryA")));
        element.diagnostics.last_mut().expect("just pushed").related =
            vec![at_node("ct-t1", "component.primaryA")];
        element.diagnostics.push(note(Severity::Warning, DiagnosticCode::RatioMismatchUnverified, "The installed ratio of CT-T1, 30000:5, differs from the programmed ratio 25000:5 and its source is stated as not verified (component.basis.source).", at_node("ct-t1", "component.basis.source")));
        element.diagnostics.last_mut().expect("just pushed").related =
            vec![at_element("rt1", &id, "currentInputs")];
    }

    // ---- 21L1 and 21L2: the two export lines ------------------------------
    let line_place = |id: &'static str,
                      name: &'static str,
                      ct: (&str, &str),
                      line: (&str, &str),
                      source: (&str, &str)| {
        Place {
        id,
        name,
        kind: DeviceKind::Relay,
        derivation: Derivation {
            current_inputs: vec![reference_input(input("i", "I", ct, "2000:5 wye", "2000:5"))],
            voltage_input: Some(vt_hv.clone()),
            cut_device_ids: ids(&[ct.0]),
            split: Some(SplitOutcome::BothSidesReachGrid),
            behind_node_ids: ids(&["hv", "t1", "g1", "uat1", "t2a", "t2b", "g2", "uat2a", "uat2b", "uat2c", "ld2", "sst", "t3", "g3", "pv1", "bess1", "c1"]),
            grid_node_ids: ids(&["grid"]),
            relay_location_node_ids: ids(&[line.0, "hv"]),
            location_class: Some(LocationClass::Interconnection),
            generation_type: Some(GenerationType::Hybrid),
            zone_unit_ids: ids(&["g1", "g2", "g3", "pv1", "bess1"]),
            application_rule: Some(6),
            simulation_location: Some(SimulationLocation::RemoteEndOfLine),
            nominal_kv: Some(kv(345.0)),
            nominal_source: Some(node_ref(source.0, source.1)),
            path_to_grid: refs(&[line, ("grid", "GRID")]),
            description: format!("{} is one of two export lines: with the cut in place both sides still reach the grid without passing a GSU transformer. Under the choice of the study the element is evaluated for all generation connected to it: interconnection, synchronous and asynchronous, row 6 of the application table.", line.1),
            ..no_derivation()
        },
        application: Some(Application::InterconnectionHybrid),
        generation: Some(plant()),
    }
    };
    let rl1 = line_place(
        "rl1",
        "21L1",
        ("ct-l1", "CT-L1"),
        ("l1", "L1"),
        ("l1", "L1"),
    );
    let rl2 = line_place(
        "rl2",
        "21L2",
        ("ct-l2", "CT-L2"),
        ("l2", "L2"),
        ("grid", "GRID"),
    );
    // The four configurations of a line relay, in their order: the whole
    // plant; G1 and G3 with the resources; the three synchronous units;
    // G1 and G3. G3 is taken at the 20 MW entered for it wherever G2 is
    // out of service.
    let plant_units = ["g1", "g2", "g3", "pv1", "bess1"];
    let without_g2 = ["g1", "g3", "pv1", "bess1"];
    let sync_units = ["g1", "g2", "g3"];
    let g1_and_g3 = ["g1", "g3"];
    const G3_AS_ENTERED: &str = "G3 is taken at the 20.00 MW entered for it in 1x1 with G1.";
    const C1_LEFT_OUT: &str =
        "Reactive device C1 is left out: only synchronous units are in service behind the element.";
    const BOTH_NOTES: &str = "G3 is taken at the 20.00 MW entered for it in 1x1 with G1. Reactive device C1 is left out: only synchronous units are in service behind the element.";
    let sc_plant = load(1198.5, 1457.9);
    let v_line = |source: (NominalSource, (&str, &str))| {
        nominal_voltage(VoltageKind::LineNominal, 0.85, 345.0, source, None)
    };
    let line_current = |family: &str, place: &Place, element: &str, setting: f64| {
        let (a, b) = (
            format!("{family}a+{}", if family == "15" { "18" } else { "19" }),
            format!("{family}b+{}", if family == "15" { "18" } else { "19" }),
        );
        vec![
            in_configurations(
                calculated(
                    &a,
                    &plant_units,
                    v_line((NominalSource::Line, ("l1", "L1"))),
                    Some(sc_plant.clone()),
                    min_pickup(3715.7, 400.0),
                    "pickup",
                    above(setting, 3715.7),
                ),
                &[
                    (&plant_units, None, ""),
                    (
                        &without_g2,
                        Some((amps(3008.9), above(setting, 3008.9))),
                        G3_AS_ENTERED,
                    ),
                    (
                        &sync_units,
                        Some((amps(3541.7), above(setting, 3541.7))),
                        C1_LEFT_OUT,
                    ),
                    (
                        &g1_and_g3,
                        Some((amps(2835.1), above(setting, 2835.1))),
                        BOTH_NOTES,
                    ),
                ],
            ),
            not_simulated(&b, place, element),
        ]
    };
    let line_distance = |place: &Place,
                         element: &str,
                         source: (NominalSource, (&str, &str)),
                         percent_all: f64,
                         percent_sync: f64| {
        // The margin of the same reach against a larger limit.
        let against = |limit: f64| 100.0 - (100.0 - percent_all) * 45.57 / limit;
        vec![
            in_configurations(
                calculated(
                    "14a+17",
                    &plant_units,
                    v_line(source),
                    Some(sc_plant.clone()),
                    max_impedance(45.57, 400.0 / 3000.0, &sc_plant, 80.0),
                    "reach",
                    percent_all,
                ),
                &[
                    (&plant_units, None, ""),
                    (
                        &without_g2,
                        Some((ohm_pri(56.27), against(56.27))),
                        G3_AS_ENTERED,
                    ),
                    (
                        &sync_units,
                        Some((ohm_pri(47.8), percent_sync)),
                        C1_LEFT_OUT,
                    ),
                    (
                        &g1_and_g3,
                        Some((ohm_pri(59.72), against(59.72))),
                        BOTH_NOTES,
                    ),
                ],
            ),
            not_simulated("14b+17", place, element),
        ]
    };
    let c1_left_out = |place: &Place, element: &str| {
        note(
            Severity::Info,
            DiagnosticCode::ReactiveDeviceNotInSynchronousCriterion,
            "In the configurations 2x1 and 1x1 with G1 reactive device C1 is not part of the criterion.",
            at_element(place.id, element, ""),
        )
    };

    let mut e = rl1.element(
        "l1-21",
        "21L",
        F::Distance,
        TowardTransmission,
        Status::Compliant,
        StatusCode::MeetsOption,
    );
    e.options = line_distance(
        &rl1,
        "l1-21",
        (NominalSource::Line, ("l1", "L1")),
        28.3,
        30.9,
    );
    e.options[0].governing = true;
    e.governing_option = Some(s("14a+17"));
    e.governing_basis = Some(GoverningBasis::LargestMargin);
    e.options_met = ids(&["14a+17"]);
    configured(&mut e, Relevant::Plant);
    let mut reach = setting(
        &rl1,
        "l1-21",
        "reach",
        "Forward reach",
        "5.000 ohm sec at 80.00 deg",
        ohm_sec(5.0),
        ohm_pri(37.5),
    );
    reach.angle_deg = Some(deg(80.0));
    e.settings = vec![reach];
    e.diagnostics = vec![c1_left_out(&rl1, "l1-21")];
    elements.push(e);

    let mut e = rl1.element(
        "l1-50s",
        "50S",
        F::Instantaneous,
        NonDirectional,
        Status::NotApplicable,
        StatusCode::NotSubjectByStatement,
    );
    e.options = line_current("15", &rl1, "l1-50s", 4500.0);
    e.options_met = ids(&["15a+18"]);
    configured(&mut e, Relevant::Plant);
    e.settings = vec![pickup(&rl1, "l1-50s", 4500.0, 400.0)];
    e.diagnostics = vec![c1_left_out(&rl1, "l1-50s")];
    e.override_result = Some(determination_result(
        OverrideKind::NotSubject,
        Some(StatementType::SchemeCannotTripOnLossOfComms),
        Vec::new(),
        without(
            Status::Compliant,
            StatusCode::MeetsOption,
            Some(Application::InterconnectionHybrid),
            Some(("15a+18", above(4500.0, 3715.7))),
            &[],
            &[],
        ),
        "Supervisory element of the POTT scheme of L1, which blocks on a loss of the channel.",
        "Scheme description SD-L1 rev 1",
    ));
    elements.push(e);

    let mut e = rl1.element(
        "l1-51ras",
        "51RAS",
        F::TimeOvercurrent,
        NonDirectional,
        Status::Excluded,
        StatusCode::Exclusion5,
    );
    e.options = line_current("15", &rl1, "l1-51ras", 2400.0);
    configured(&mut e, Relevant::Plant);
    e.settings = vec![pickup(&rl1, "l1-51ras", 2400.0, 400.0)];
    e.diagnostics = vec![c1_left_out(&rl1, "l1-51ras")];
    elements.push(claimed(
        e,
        5,
        "Arms the generation runback of the Remedial Action Scheme only.",
        "RAS description RAS-12 rev 4",
    ));

    // 21L of L2: stated to be on a Transmission line; non-directional, so
    // the characteristic is tested reversed as well.
    let mut e = rl2.element(
        "l2-21",
        "21L",
        F::Distance,
        NonDirectional,
        Status::NotApplicable,
        StatusCode::NotSubjectByStatement,
    );
    e.options = line_distance(
        &rl2,
        "l2-21",
        (NominalSource::Grid, ("grid", "GRID")),
        9.1,
        13.4,
    );
    e.options[0].characteristic = Some(characteristic(CharacteristicOrientation::Reversed, 5.523));
    e.options_met = ids(&["14a+17"]);
    configured(&mut e, Relevant::Plant);
    let mut reach = setting(
        &rl2,
        "l2-21",
        "reach",
        "Reach",
        "6.340 ohm sec at 80.00 deg",
        ohm_sec(6.34),
        ohm_pri(47.55),
    );
    reach.angle_deg = Some(deg(80.0));
    e.settings = vec![reach];
    e.diagnostics = vec![c1_left_out(&rl2, "l2-21")];
    e.override_result = Some(determination_result(
        OverrideKind::NotSubject,
        Some(StatementType::TransmissionLine),
        Vec::new(),
        without(
            Status::Compliant,
            StatusCode::MeetsOption,
            Some(Application::InterconnectionHybrid),
            Some(("14a+17", 9.1)),
            &[],
            &[],
        ),
        "L2 also carries the load of the neighbouring substation and is subject to PRC-023.",
        "Transmission Planner letter TP-2025-17",
    ));
    elements.push(e);

    // 50L of L2: an Error on its own record.
    let mut e = rl2.element(
        "l2-50",
        "50L",
        F::Instantaneous,
        NonDirectional,
        Status::Incomplete,
        StatusCode::ModelError,
    );
    let out_of_range = "The pickup of the element is outside its range.";
    e.options = vec![
        option("15a+18", Availability::InvalidInputs, out_of_range),
        option("15b+18", Availability::InvalidInputs, out_of_range),
    ];
    e.diagnostics = vec![note(
        Severity::Error,
        DiagnosticCode::ValueOutOfRange,
        "The pickup of 50L is 0.000 A sec; it must be above 0.",
        at_element("rl2", "l2-50", "function.pickup.value"),
    )];
    elements.push(e);

    // ---- 11T2A: on one of two GSU transformers in parallel ----------------
    let rt2a = Place {
        id: "rt2a",
        name: "11T2A",
        kind: DeviceKind::Relay,
        derivation: Derivation {
            current_inputs: vec![reference_input(input("i", "I", ("ct-t2a", "CT-T2A"), "1000:5 wye", "1000:5"))],
            cut_device_ids: ids(&["ct-t2a"]),
            split: Some(SplitOutcome::BothSidesReachGrid),
            grid_node_ids: ids(&["grid"]),
            application_rule: Some(3),
            description: s("CT-T2A is at the high-voltage terminals of T2A, which is in parallel with T2B: with the cut in place both sides still reach the grid, one of them only through a GSU transformer. The tool does not decide which generation the element carries."),
            ..no_derivation()
        },
        application: None,
        generation: None,
    };
    let paths = |lifted: bool| unsupported(NotSupportedCode::ParallelPaths, &["ct-t2a"], lifted);
    let mut e = rt2a.element(
        "t2a-51",
        "51T",
        F::TimeOvercurrent,
        NonDirectional,
        Status::NotSupported,
        StatusCode::NotSupported,
    );
    e.not_supported = vec![paths(false)];
    elements.push(e);

    // With the application and the unit named by the user the tool has
    // a class and a criterion.
    let sc_g2 = load(258.75, 310.5);
    let with_units = |mut element: ElementResult, family: &str| {
        let id = element.element_id.clone();
        let derivation = element.derivation.as_mut().expect("an enabled element");
        derivation.relay_location_node_ids = ids(&["t2a", "hv"]);
        derivation.location_class = Some(LocationClass::Interconnection);
        derivation.generation_type = Some(GenerationType::Synchronous);
        derivation.nominal_kv = Some(kv(345.0));
        derivation.nominal_source = Some(node_ref("hv", "345 kV"));
        element.application = Some(Application::InterconnectionSync);
        element.generation = Some(generation(
            GenerationType::Synchronous,
            vec![g2()],
            Vec::new(),
        ));
        element.not_supported = vec![paths(true)];
        configured(&mut element, Relevant::G2);
        let simulated_option = format!("{family}b");
        let override_field = |name: &str, expects: &str| {
            missing(at_element("rt2a", &id, &format!("elementOverride.{name}")), MissingKind::Value, expects, "11T2A", "No simulation result is used without a split: enter the criterion and the voltage in the override to evaluate the option.", &[simulated_option.as_str()], false)
        };
        element.options.push(OptionResult {
            missing: vec![
                override_field("load", "MW and Mvar, margin of Table 1 included"),
                override_field("voltageKv", "kV line-to-line"),
            ],
            ..option(
                &simulated_option,
                Availability::MissingInputs,
                "The criterion and the voltage are not entered in the override.",
            )
        });
        element.missing = element.options.last().expect("just pushed").missing.clone();
        element.override_result = Some(determination_result(
            OverrideKind::Calculation,
            None,
            vec![
                field(
                    OverrideField::Application,
                    "interconnectionSync",
                    None,
                    None,
                ),
                field(OverrideField::UnitsBehind, "G2", None, None),
            ],
            without(
                Status::NotSupported,
                StatusCode::NotSupported,
                None,
                None,
                &[NotSupportedCode::ParallelPaths],
                &[],
            ),
            REASON_T2A,
            "",
        ));
        element
    };
    let mut e = rt2a.element(
        "t2a-67",
        "67T",
        F::DirectionalTimeOvercurrent,
        TowardTransmission,
        Status::Compliant,
        StatusCode::MeetsOption,
    );
    let mut o16a = calculated(
        "16a",
        &["g2"],
        v_line(hv_bus),
        Some(sc_g2.clone()),
        min_pickup(795.8, 200.0),
        "pickup",
        above(1000.0, 795.8),
    );
    o16a.governing = true;
    e.options = vec![o16a];
    e.governing_option = Some(s("16a"));
    e.governing_basis = Some(GoverningBasis::LargestMargin);
    e.options_met = ids(&["16a"]);
    e.settings = vec![pickup(&rt2a, "t2a-67", 1000.0, 200.0)];
    elements.push(with_units(e, "16"));

    // The same override, and Exclusion 7 checked with it: excluded only
    // with the override.
    let mut e = rt2a.element(
        "t2a-51t",
        "51TOL",
        F::TimeOvercurrent,
        NonDirectional,
        Status::Excluded,
        StatusCode::Exclusion7,
    );
    e.options = vec![calculated(
        "15a",
        &["g2"],
        v_line(hv_bus),
        Some(sc_g2),
        min_pickup(795.8, 200.0),
        "pickup",
        above(600.0, 795.8),
    )];
    e.settings = vec![pickup(&rt2a, "t2a-51t", 600.0, 200.0)];
    e.exclusion = Some(claim(
        7,
        "Thermal overload element of T2A; the operator has more than 15 minutes to respond.",
        "SS-11T2A rev 1, sheet 4",
        ExclusionCheck::Verified,
        &format!("Checked with the user's override in effect (\"{REASON_T2A}\"): operates in 1320.0 s at 795.8 A, the largest limit of the available options; at least 900 s."),
        true,
    ));
    elements.push(with_units(e, "15"));

    // ---- 11G2: terminals of G2, whose two GSU transformers differ ---------
    let rg2 = Place {
        id: "rg2",
        name: "11G2",
        kind: DeviceKind::Relay,
        derivation: Derivation {
            current_inputs: vec![reference_input(input("i1", "I1", ("ct-g2", "CT-G2"), "12000:5 wye", "12000:5"))],
            cut_device_ids: ids(&["ct-g2"]),
            split: Some(SplitOutcome::Split),
            behind_node_ids: ids(&["g2"]),
            grid_node_ids: ids(&["grid"]),
            relay_location_node_ids: ids(&["t2a", "t2b", "uat2a", "uat2b", "uat2c", "ld2"]),
            location_class: Some(LocationClass::GeneratorSide),
            generation_type: Some(GenerationType::Synchronous),
            zone_unit_ids: ids(&["g2"]),
            application_rule: Some(8),
            simulation_location: Some(SimulationLocation::GeneratorBus),
            nominal_kv: Some(kv(18.0)),
            nominal_source: Some(node_ref("g2", "G2")),
            path_to_grid: to_grid(&[("t2a", "T2A")]),
            transformers: vec![transformer(("t2a", "T2A"), TransformerRole::Gsu, ("lv", "hv"), (18.0, 345.0), "DETC on hv, in service 345.0 kV", impedance("hv-lv", 140.0, 0.003, 0.11, ImpedanceSource::EnteredRAndX))],
            description: s("CT-G2 is at the terminals of unit G2 and has the unit alone behind it: generator side, synchronous, row 8 of the application table. The generator bus is served by T2A and T2B, whose ratios in service differ."),
            ..no_derivation()
        },
        application: Some(Application::SyncGenerator),
        generation: Some(generation(GenerationType::Synchronous, vec![g2()], Vec::new())),
    };
    let parallel_gsu = || unsupported(NotSupportedCode::ParallelGsu, &["t2a", "t2b"], false);
    let not_calculated = |codes: &str| {
        let reason = format!("The arrangement is not supported ({codes}): nothing is calculated.");
        ["2a", "2b", "2c"]
            .map(|id| option(id, Availability::NotAvailable, &reason))
            .to_vec()
    };
    let mut e = rg2.element(
        "g2-51",
        "51G",
        F::TimeOvercurrent,
        NonDirectional,
        Status::NotSupported,
        StatusCode::NotSupported,
    );
    e.not_supported = vec![parallel_gsu()];
    e.options = not_calculated("parallel-gsu");
    elements.push(e);

    // 51S sums two inputs with different ratios; the user records an
    // evaluation of his own.
    let mut e = rg2.element(
        "g2-51s",
        "51S",
        F::TimeOvercurrent,
        NonDirectional,
        Status::EntityEvaluated,
        StatusCode::OwnEvaluation,
    );
    let derivation = e.derivation.as_mut().expect("an enabled element");
    derivation.current_inputs.push(input(
        "i2",
        "I2",
        ("ct-g2b", "CT-G2B"),
        "8000:5 wye",
        "8000:5",
    ));
    derivation.cut_device_ids = ids(&["ct-g2", "ct-g2b"]);
    e.not_supported = vec![
        parallel_gsu(),
        unsupported(
            NotSupportedCode::SummedInputsDifferentRatio,
            &["ct-g2", "ct-g2b"],
            false,
        ),
    ];
    e.options = not_calculated("parallel-gsu, summed-inputs-different-ratio");
    e.override_result = Some(determination_result(
        OverrideKind::OwnEvaluation,
        None,
        Vec::new(),
        without(Status::NotSupported, StatusCode::NotSupported, Some(Application::SyncGenerator), None, &[NotSupportedCode::ParallelGsu, NotSupportedCode::SummedInputsDifferentRatio], &[]),
        "Evaluated by hand on the summed current, scaled to the ratio of input I1; Option 2a is met with a margin of 6 %.",
        "Calc sheet CS-G2-51S rev 0",
    ));
    elements.push(e);

    // ---- 51U1: high-voltage side of UAT1 ----------------------------------
    let ru1 = Place {
        id: "ru1",
        name: "51U1",
        kind: DeviceKind::Relay,
        derivation: Derivation {
            current_inputs: vec![reference_input(input("i", "I", ("ct-u1", "CT-U1"), "2000:5 wye", "2000:5"))],
            voltage_input: None,
            cut_device_ids: ids(&["ct-u1"]),
            behind_node_ids: ids(&["uat1"]),
            relay_location_node_ids: ids(&["t1", "g1"]),
            location_class: Some(LocationClass::Uat),
            generation_type: None,
            application_rule: Some(4),
            simulation_location: None,
            description: s("Behind CT-U1 is the high-voltage terminal of UAT1 and no generating unit: unit auxiliary transformer, row 4 of the application table."),
            ..rg1.derivation.clone()
        },
        application: Some(Application::Uat),
        generation: None,
    };
    let uat1 = || UatUse {
        transformer: node_ref("uat1", "UAT1"),
        max_mva: Some(mva(60.0)),
        rated_current: Some(amps(1574.6)),
        associated_units: refs(&[("g1", "G1")]),
        associated_mw: Some(mw(710.0)),
        measured_current: Some(amps(1100.0)),
        measurement_mw: Some(mw(712.0)),
        measurement: MeasurementUse::Usable,
    };
    let not_used = || {
        voltage(
            VoltageKind::NotUsed,
            None,
            "The option compares currents; no voltage of Table 1 is used.",
        )
    };
    let uat_winding = |per_kv: f64, node: (&str, &str)| {
        nominal_voltage(
            VoltageKind::UatWindingNominal,
            1.0,
            per_kv,
            (NominalSource::UatWinding, node),
            None,
        )
    };

    let mut e = ru1.element(
        "u1-51",
        "51U",
        F::TimeOvercurrent,
        NonDirectional,
        Status::Compliant,
        StatusCode::MeetsOption,
    );
    let mut o13b = calculated(
        "13b",
        &["g1"],
        not_used(),
        None,
        min_pickup(1650.0, 400.0),
        "pickup",
        above(2800.0, 1650.0),
    );
    o13b.governing = true;
    o13b.steps[0]
        .basis
        .push(s("assumption:uat-measurement-at-real-power-basis"));
    e.options = vec![
        calculated(
            "13a",
            &["g1"],
            uat_winding(22.0, ("uat1", "UAT1")),
            Some(load(81.0, 39.23)),
            min_pickup(2361.9, 400.0),
            "pickup",
            above(2800.0, 2361.9),
        ),
        o13b,
    ];
    e.governing_option = Some(s("13b"));
    e.governing_basis = Some(GoverningBasis::LargestMargin);
    e.options_met = ids(&["13a", "13b"]);
    // Options 13a and 13b do not depend on the generation: they are
    // evaluated once and the element has no configuration.
    e.uats = vec![uat1()];
    e.settings = vec![pickup(&ru1, "u1-51", 2800.0, 400.0)];
    e.exclusion = Some(claim(
        7,
        "Overload element of UAT1.",
        "",
        ExclusionCheck::Failed,
        "Operates in 412.0 s at 2361.9 A, the largest limit of the available options; at least 900 s is required.",
        false,
    ));
    e.diagnostics = vec![note(Severity::Warning, DiagnosticCode::ExclusionCheckFailed, "Exclusion 7 does not hold for 51U: it operates in 412.0 s at 2361.9 A. The element is evaluated.", at_element("ru1", "u1-51", "exclusion"))];
    elements.push(e);

    let mut e = ru1.element(
        "u1-67",
        "67U",
        F::DirectionalTimeOvercurrent,
        TowardTransmission,
        Status::NotApplicable,
        StatusCode::DirectionalAwayFromUat,
    );
    e.uats = vec![uat1()];
    elements.push(e);

    // 51UA: stated not to trip the generator; without the statement an
    // Error on its own record leaves it incomplete.
    let mut e = ru1.element(
        "u1-51a",
        "51UA",
        F::TimeOvercurrent,
        NonDirectional,
        Status::NotApplicable,
        StatusCode::NotSubjectByStatement,
    );
    let contradiction = "The kind of the element contradicts its curve.";
    e.options = vec![
        option("13a", Availability::InvalidInputs, contradiction),
        option("13b", Availability::InvalidInputs, contradiction),
    ];
    e.uats = vec![uat1()];
    e.diagnostics = vec![note(
        Severity::Error,
        DiagnosticCode::OvercurrentKindContradictsCurve,
        "51UA is entered as an inverse-time element with a definite-time curve.",
        at_element("ru1", "u1-51a", "function.kind"),
    )];
    e.diagnostics[0].related = vec![at_element("ru1", "u1-51a", "function.curve.family")];
    e.override_result = Some(determination_result(
        OverrideKind::NotSubject,
        Some(StatementType::DoesNotTripGenerator),
        Vec::new(),
        without(
            Status::Incomplete,
            StatusCode::ModelError,
            Some(Application::Uat),
            None,
            &[],
            &[DiagnosticCode::OvercurrentKindContradictsCurve],
        ),
        "51UA trips the auxiliary bus tie only; the generator stays in service on UAT1.",
        "Trip matrix TM-U1 rev 2",
    ));
    elements.push(e);

    let mut e = ru1.element(
        "u1-21",
        "21U",
        F::Distance,
        TowardTransmission,
        Status::NotSupported,
        StatusCode::NotSupported,
    );
    e.not_supported = vec![unsupported(
        NotSupportedCode::NoTable1Criterion,
        &["uat1"],
        false,
    )];
    e.uats = vec![uat1()];
    elements.push(e);

    // ---- 51U1L: low-voltage side of UAT1 ----------------------------------
    let ru1l = Place {
        id: "ru1l",
        name: "51U1L",
        kind: DeviceKind::Relay,
        derivation: Derivation {
            current_inputs: vec![reference_input(input("iw1", "IW1", ("ct-u1l", "CT-U1L"), "6000:5 wye", "6000:5"))],
            cut_device_ids: ids(&["ct-u1l"]),
            split: Some(SplitOutcome::NeitherSideReachesGrid),
            relay_location_node_ids: ids(&["uat1", "aux1"]),
            location_class: Some(LocationClass::UatLowSide),
            application_rule: Some(1),
            nominal_kv: Some(kv(6.9)),
            nominal_source: Some(node_ref("aux1", "AUX-1")),
            description: s("With the unit auxiliary transformers opened neither side of CT-U1L reaches the grid; with them joined one does: low-voltage side of a unit auxiliary transformer, row 1 of the application table."),
            ..no_derivation()
        },
        application: None,
        generation: None,
    };
    elements.push(ru1l.element(
        "u1l-51",
        "51UL",
        F::TimeOvercurrent,
        NonDirectional,
        Status::NotApplicable,
        StatusCode::LowSideUat,
    ));

    // 51DG, on the feeder of diesel unit DG1 of the auxiliary bus: the one
    // liberty of the sample (see `full_evaluation`).
    let mut e = ru1l.element(
        "u1l-51g",
        "51DG",
        F::TimeOvercurrent,
        NonDirectional,
        Status::NotSupported,
        StatusCode::NotSupported,
    );
    let derivation = e.derivation.as_mut().expect("an enabled element");
    derivation.current_inputs = vec![reference_input(input(
        "iw2",
        "IW2",
        ("ct-dg", "CT-DG"),
        "600:5 wye",
        "600:5",
    ))];
    derivation.cut_device_ids = ids(&["ct-dg"]);
    derivation.description = s("Unit DG1 is connected to the auxiliary bus of UAT1 and reaches the grid only through that unit auxiliary transformer. The tool does not place the unit.");
    let mut behind_uat = unsupported(
        NotSupportedCode::GenerationBehindUat,
        &["dg1", "uat1"],
        false,
    );
    behind_uat.text = behind_uat
        .text
        .replacen("{name}", "DG1", 1)
        .replacen("{name}", "UAT1", 1);
    e.not_supported = vec![behind_uat];
    elements.push(e);

    // ---- 51U2: the UAT feeder of block 2, which also supplies a load ------
    let ru2 = Place {
        id: "ru2",
        name: "51U2",
        kind: DeviceKind::Relay,
        derivation: Derivation {
            current_inputs: vec![reference_input(input("i", "I", ("ct-u2", "CT-U2"), "1500:5 wye", "1500:5"))],
            cut_device_ids: ids(&["ct-u2"]),
            behind_node_ids: ids(&["uat2a", "uat2b", "uat2c", "ld2"]),
            relay_location_node_ids: ids(&["t2a", "t2b", "g2"]),
            location_class: Some(LocationClass::Uat),
            generation_type: None,
            application_rule: Some(4),
            simulation_location: None,
            description: s("Behind CT-U2 are the high-voltage terminals of UAT2A, UAT2B and UAT2C, load LD2 and no generating unit: unit auxiliary transformer, row 4 of the application table."),
            ..rg2.derivation.clone()
        },
        application: Some(Application::Uat),
        generation: None,
    };
    let mut e = ru2.element(
        "u2-51",
        "51U2F",
        F::TimeOvercurrent,
        NonDirectional,
        Status::NonCompliant,
        StatusCode::DoesNotMeetElectedOption,
    );
    let entered = load(52.0, 25.18);
    let mut o13a = calculated(
        "13a",
        &["g2"],
        uat_winding(18.0, ("uat2a", "UAT2A")),
        Some(entered),
        min_pickup(1853.3, 300.0),
        "pickup",
        above(1700.0, 1853.3),
    );
    o13a.entered_criterion = true;
    o13a.elected = true;
    o13a.governing = true;
    o13a.steps[0].description = s("S_c as entered by the user, margin of Table 1 included.");
    o13a.steps[0].basis.push(s("assumption:uat-limits-summed"));
    e.options = vec![
        o13a,
        option(
            "13b",
            Availability::NotAvailable,
            "The override names Option 13a: this option alone decides.",
        ),
    ];
    e.governing_option = Some(s("13a"));
    e.governing_basis = Some(GoverningBasis::Elected);
    e.elected_option = Some(s("13a"));
    // Options 13a and 13b do not depend on the generation: they are
    // evaluated once and the element has no configuration.
    e.settings = vec![pickup(&ru2, "u2-51", 1700.0, 300.0)];
    e.not_supported = vec![unsupported(
        NotSupportedCode::SharedUatFeeder,
        &["uat2a", "uat2b", "uat2c", "ld2"],
        true,
    )];
    let uat2 = |node: (&str, &str),
                measured: Option<f64>,
                measurement_mw: Option<f64>,
                measurement: MeasurementUse| UatUse {
        transformer: node_ref(node.0, node.1),
        max_mva: Some(mva(10.0)),
        rated_current: Some(amps(320.8)),
        associated_units: refs(&[("g2", "G2")]),
        associated_mw: Some(mw(225.0)),
        measured_current: measured.map(amps),
        measurement_mw: measurement_mw.map(mw),
        measurement,
    };
    e.uats = vec![
        uat2(("uat2a", "UAT2A"), None, None, MeasurementUse::NotEntered),
        uat2(
            ("uat2b", "UAT2B"),
            Some(210.0),
            None,
            MeasurementUse::Incomplete,
        ),
        uat2(
            ("uat2c", "UAT2C"),
            Some(205.0),
            Some(180.0),
            MeasurementUse::NotUsable,
        ),
    ];
    e.diagnostics = vec![note(Severity::Warning, DiagnosticCode::MeasurementNotUsable, "The current of UAT2C was measured at 180.00 MW, below the Real Power basis of G2, 225.00 MW.", at_node("uat2c", "component.measurement.generatorMw"))];
    e.override_result = Some(determination_result(
        OverrideKind::Calculation,
        None,
        vec![field(OverrideField::Option, "13a", None, None), field(OverrideField::Load, "52.00 MW + j25.18 Mvar (57.78 MVA)", None, None)],
        without(Status::NotSupported, StatusCode::NotSupported, Some(Application::Uat), None, &[NotSupportedCode::SharedUatFeeder], &[]),
        "The feeder also supplies LD2; the criterion is entered for the three transformers and the load.",
        "Calc sheet CS-U2 rev 1",
    ));
    elements.push(e);

    // ---- 51ST: the station service transformer, a load ---------------------
    let rst = Place {
        id: "rst",
        name: "51ST",
        kind: DeviceKind::Relay,
        derivation: Derivation {
            current_inputs: vec![reference_input(input("i", "I", ("ct-st", "CT-ST"), "200:5 wye", "200:5"))],
            cut_device_ids: ids(&["ct-st"]),
            split: Some(SplitOutcome::Split),
            behind_node_ids: ids(&["sst"]),
            grid_node_ids: ids(&["grid"]),
            relay_location_node_ids: ids(&["hv"]),
            location_class: Some(LocationClass::NoGeneration),
            application_rule: Some(5),
            nominal_kv: Some(kv(345.0)),
            nominal_source: Some(node_ref("hv", "345 kV")),
            path_to_grid: refs(&[("hv", "345 kV"), ("l1", "L1"), ("grid", "GRID")]),
            description: s("Behind CT-ST is station service transformer SST, which supplies load only: no generating unit, row 5 of the application table."),
            ..no_derivation()
        },
        application: None,
        generation: None,
    };
    elements.push(rst.element(
        "st-51",
        "51ST",
        F::TimeOvercurrent,
        NonDirectional,
        Status::NotApplicable,
        StatusCode::NoGeneratingUnitBehind,
    ));

    // ---- 11G3: feeder of G3 on three-winding transformer T3 ---------------
    let block3 = |ct: (&str, &str),
                  ratio: &str,
                  behind: &[&str],
                  bus: (&str, &str),
                  bus_kv: f64,
                  on_path: TransformerOnPath| Derivation {
        current_inputs: vec![reference_input(input(
            "i",
            "I",
            ct,
            &format!("{ratio} wye"),
            ratio,
        ))],
        cut_device_ids: ids(&[ct.0]),
        split: Some(SplitOutcome::Split),
        behind_node_ids: ids(behind),
        grid_node_ids: ids(&["grid"]),
        relay_location_node_ids: ids(&[bus.0, "t3"]),
        location_class: Some(LocationClass::GeneratorSide),
        zone_unit_ids: ids(&["g3", "pv1", "bess1"]),
        simulation_location: Some(SimulationLocation::GeneratorBus),
        nominal_kv: Some(kv(bus_kv)),
        nominal_source: Some(node_ref(bus.0, bus.1)),
        path_to_grid: to_grid(&[("t3", "T3")]),
        transformers: vec![on_path],
        ..no_derivation()
    };
    let rg3 = Place {
        id: "rg3",
        name: "11G3",
        kind: DeviceKind::Relay,
        derivation: Derivation {
            generation_type: Some(GenerationType::Synchronous),
            application_rule: Some(8),
            description: s("Behind CT-G3 is unit G3, fewer units than the generator zone of three-winding transformer T3 holds: generator side, synchronous, row 8 of the application table."),
            ..block3(("ct-g3", "CT-G3"), "3000:5", &["g3"], ("bus13", "13.8 kV"), 13.8, t3("hv-lv", 13.8, ImpedanceSource::EnteredZAndXOverR))
        },
        application: Some(Application::SyncGenerator),
        generation: Some(generation(GenerationType::Synchronous, vec![g3()], Vec::new())),
    };
    let mut e = rg3.element(
        "g3-51",
        "51G",
        F::TimeOvercurrent,
        NonDirectional,
        Status::Compliant,
        StatusCode::MeetsOption,
    );
    // The options of an overcurrent element on CT-G3: 2a and 2b calculated,
    // 2c without a simulation result.
    let g3_current = |element: &str, pickup_a: f64| {
        let sc_g3 = load(36.8, 55.2);
        let v_g3_b = VoltageBasis {
            per_unit: Some(pu(0.97246)),
            nominal_kv: Some(kv(345.0)),
            nominal_source: Some(NominalSource::Bus),
            nominal_source_node: Some(node_ref("hv", "345 kV")),
            ratio_product: Some(number(13.8 / 345.0)),
            ratio_transformer_ids: ids(&["t3"]),
            method: Some(VoltageMethod::ThreeWindingStar),
            iterations: Some(4),
            ..voltage(
                VoltageKind::CalculatedThreeWinding,
                Some(13.42),
                "Calculated at the 13.8 kV bus through the star equivalent of T3",
            )
        };
        let mut o2b = calculated(
            "2b",
            &["g3"],
            v_g3_b,
            Some(sc_g3.clone()),
            min_pickup(2854.1, 600.0),
            "pickup",
            above(pickup_a, 2854.1),
        );
        o2b.steps.insert(
            0,
            voltage_step(
                "star equivalent of the design rules, section 8.6",
                &[
                    "nominal-voltage-is-system-nominal",
                    "calculated-voltage-per-unit-convention",
                    "calculated-voltage-flow-of-the-zone",
                    "three-winding-star-equivalent",
                ],
                13.42,
            ),
        );
        // The four configurations of an element of 11G3, in their order:
        // G3 at the 20 MW entered for "1x1 with G1" and at its Real Power
        // basis in "2x1", each with the resources in service and without
        // them. Option 2a does not read the resources: the first
        // configuration with G3 at its basis governs. The calculated
        // voltage of Option 2b is lowest without the resources.
        const G3_AS_ENTERED: &str = "G3 is taken at the 20.00 MW entered for it in 1x1 with G1.";
        let lower = |limit: f64| Some((amps(limit), above(pickup_a, limit)));
        let o2a = in_configurations(
            calculated(
                "2a",
                &["g3"],
                nominal_voltage(
                    VoltageKind::TurnsRatio,
                    0.95,
                    345.0,
                    hv_bus,
                    Some((13.8 / 345.0, "t3")),
                ),
                Some(sc_g3),
                min_pickup(2921.6, 600.0),
                "pickup",
                above(pickup_a, 2921.6),
            ),
            &[
                (&["g3"], lower(2633.4), G3_AS_ENTERED),
                (&["g3"], None, ""),
                (&["g3"], lower(2633.4), G3_AS_ENTERED),
                (&["g3"], None, ""),
            ],
        );
        let mut o2b = in_configurations(
            o2b,
            &[
                (&["g3"], lower(2559.2), G3_AS_ENTERED),
                (&["g3"], lower(2835.1), ""),
                (&["g3"], lower(2576.4), G3_AS_ENTERED),
                (&["g3"], None, ""),
            ],
        );
        for (outcome, volts) in o2b.configurations.iter_mut().zip([13.49, 13.51, 13.40]) {
            outcome.voltage_kv = Some(kv(volts));
            outcome.voltage_pu = Some(pu(volts / 13.8));
        }
        vec![o2a, o2b, not_simulated("2c", &rg3, element)]
    };
    e.options = g3_current("g3-51", 3200.0);
    e.options[1].governing = true;
    e.governing_option = Some(s("2b"));
    e.governing_basis = Some(GoverningBasis::LargestMargin);
    e.options_met = ids(&["2a", "2b"]);
    configured(&mut e, Relevant::G3Zone);
    e.missing = e.options[2].missing.clone();
    e.settings = vec![pickup(&rg3, "g3-51", 3200.0, 600.0)];
    elements.push(e);

    // 50G: an override of kind calculation that is not finished. Its reason
    // is not entered, so the override is not applied and decides the status
    // (architecture 16.1, rule 2, and 16.4, rule 5): the other parts are
    // those of the run without it, in which both calculated options are
    // met, and no option governs.
    let mut e = rg3.element(
        "g3-50",
        "50G",
        F::Instantaneous,
        NonDirectional,
        Status::Incomplete,
        StatusCode::InputsMissing,
    );
    e.options = g3_current("g3-50", 4000.0);
    e.options_met = ids(&["2a", "2b"]);
    configured(&mut e, Relevant::G3Zone);
    e.settings = vec![pickup(&rg3, "g3-50", 4000.0, 600.0)];
    e.missing = vec![missing(
        at_element("rg3", "g3-50", "elementOverride.reason"),
        MissingKind::Value,
        "the reason for the override",
        "11G3",
        "Enter the reason for the override of 50G, or remove the override.",
        &[],
        true,
    )];
    e.missing.extend(e.options[2].missing.clone());
    e.override_result = Some(OverrideResult {
        reason: String::new(),
        reference: String::new(),
        ..determination_result(
            OverrideKind::Calculation,
            None,
            vec![field(OverrideField::UnitsBehind, "G3", Some("G3"), None)],
            without(
                Status::Compliant,
                StatusCode::MeetsOption,
                Some(Application::SyncGenerator),
                Some(("2b", above(4000.0, 2854.1))),
                &[],
                &[],
            ),
            "",
            "",
        )
    });
    elements.push(e);

    // ---- 51PV: feeder of PV1 and C1 on the 34.5 kV winding of T3 ----------
    let rpv = Place {
        id: "rpv",
        name: "51PV",
        kind: DeviceKind::Relay,
        derivation: Derivation {
            generation_type: Some(GenerationType::Asynchronous),
            application_rule: Some(10),
            description: s("Behind CT-PV are resource PV1 and reactive device C1, fewer units than the generator zone of three-winding transformer T3 holds: generator side, asynchronous, row 10 of the application table."),
            ..block3(("ct-pv", "CT-PV"), "1200:5", &["pv1", "c1"], ("bus34", "34.5 kV"), 34.5, t3("hv-tv", 34.5, ImpedanceSource::PureReactance))
        },
        application: Some(Application::AsyncGenerator),
        generation: Some(with_c1(generation(GenerationType::Asynchronous, Vec::new(), vec![pv1()]))),
    };

    // 51F: written out in full; meets Option 5b and not Option 5a.
    let mut e = rpv.element(
        "pv-51",
        "51F",
        F::TimeOvercurrent,
        NonDirectional,
        Status::Compliant,
        StatusCode::MeetsOption,
    );
    let v_pv = nominal_voltage(
        VoltageKind::TurnsRatio,
        1.0,
        345.0,
        hv_bus,
        Some((34.5 / 345.0, "t3")),
    );
    let mut o5a = calculated(
        "5a",
        &["pv1"],
        v_pv,
        Some(load(61.75, 35.9)),
        min_pickup(1195.4, 240.0),
        "pickup",
        above(1150.0, 1195.4),
    );
    o5a.steps[0]
        .basis
        .push(s("assumption:asynchronous-criterion-at-rated-power-factor"));
    let mut o5b = calculated(
        "5b",
        &["pv1"],
        not_used(),
        None,
        Limit {
            in_setting_unit: amps(1042.6).text,
            ..limit(LimitKind::CharacteristicClearance, Some(amps(1042.6)), None, "The characteristic at its lower tolerance limits must stay above the capability of the resources at every time.")
        },
        "curve",
        1.6,
    );
    o5b.governing = true;
    o5b.steps[0] = CalcStep {
        symbol: s("I_cap"),
        description: s("Capability of PV1 and C1 at 10.0 s, vector sum at rated power factor"),
        formula: s("|S_PV1 + jQ_C1| / (sqrt(3) x V)"),
        substitution: s("62.30 MVA and 34.500 kV"),
        result: amps(1042.6).text,
        value: Some(1042.6),
        angle_deg: None,
        unit: Some(Unit::APrimary),
        reference: s("Table 1, Option 5b; design rules, section 14.3"),
        basis: ids(&[
            "choice:capability-sum",
            "assumption:option-5b-test-at-tolerance-limits",
            "assumption:capability-in-multiples-of-basis-current",
        ]),
    };
    o5b.characteristic = Some(CharacteristicOutcome {
        operating_intervals: Vec::new(),
        reach_at_load_angle: None,
        orientation: None,
        clearance_percent: Some(margin(1.6)),
        limiting_time_s: Some(seconds(10.0)),
        limiting_current: Some(amps(1042.6)),
        capability_arithmetic: Some(amps(1163.1)),
        capability_vector: Some(amps(1042.6)),
        text: s("At 10.0 s the element operates from 1059.3 A and the resources supply 1042.6 A by the vector sum."),
    });
    e.options = vec![o5a, o5b];
    e.governing_option = Some(s("5b"));
    e.governing_basis = Some(GoverningBasis::LargestMargin);
    e.options_met = ids(&["5b"]);
    configured(&mut e, Relevant::Pv1);
    e.settings = vec![pickup(&rpv, "pv-51", 1150.0, 240.0)];
    e.inputs = vec![InputValue {
        name: s("Aggregate nameplate of PV1"),
        symbol: s("S_PV1"),
        value: mva(50.0),
        at: Some(at_node("pv1", "component.unitMva")),
        source_name: s("PV1"),
        reference: s("Interconnection agreement, exhibit B"),
    }];
    e.diagnostics = vec![note(Severity::Warning, DiagnosticCode::ChoiceChangesOutcome, "Option 5b of 51F is met with the vector sum of the capabilities, 1042.6 A, and not with the arithmetic sum, 1163.1 A.", at_project_field("study.capabilitySum"))];
    e.tcc_plot = Some(TccPlot {
        series: vec![
            series(
                "pv-51:nominal",
                "51F",
                TccRole::Nominal,
                Some("pv-51"),
                None,
                &[(1150.0, 300.0), (1725.0, 12.0), (3450.0, 2.1)],
            ),
            series(
                "pv-51:lower",
                "51F, lower tolerance limits",
                TccRole::LowerTolerance,
                Some("pv-51"),
                None,
                &[(1115.5, 285.0), (1673.3, 11.4), (3346.5, 2.0)],
            ),
            series(
                "pv-51:upper",
                "51F, upper tolerance limits",
                TccRole::UpperTolerance,
                Some("pv-51"),
                None,
                &[(1184.5, 315.0), (1776.8, 12.6), (3553.5, 2.2)],
            ),
            series(
                "capability",
                "Capability of PV1 and C1",
                TccRole::Capability,
                None,
                Some("5b"),
                &[(1251.1, 1.0), (1042.6, 10.0), (906.6, 1000.0)],
            ),
        ],
        markers: vec![
            marker("Pickup", TccMarkerRole::Pickup, None, 1150.0, None),
            marker("5a limit", TccMarkerRole::Limit, Some("5a"), 1195.4, None),
            marker(
                "Rated current of PV1",
                TccMarkerRole::RatedCurrent,
                None,
                836.7,
                None,
            ),
            marker(
                "Smallest clearance",
                TccMarkerRole::CheckPoint,
                Some("5b"),
                1042.6,
                Some(10.0),
            ),
        ],
    });
    elements.push(e);

    // 50F: nothing can be said yet. One missing input of every kind, each
    // in a form of architecture 19.2 ("Missing connections and components")
    // and 17.3, item 1. What it lists is a liberty of the sample (see
    // `full_evaluation`).
    let mut e = rpv.element(
        "pv-50",
        "50F",
        F::Instantaneous,
        NonDirectional,
        Status::Incomplete,
        StatusCode::InputsMissing,
    );
    let required = vec![
        missing(
            at_element("rpv", "pv-50", "function.pickup.value"),
            MissingKind::Value,
            "A sec",
            "51PV",
            "Enter the pickup of 50F.",
            &["5a", "5b"],
            true,
        ),
        missing(
            at_node("ct-pv", "component.connection"),
            MissingKind::Choice,
            "wye or delta",
            "CT-PV",
            "Select the connection of CT-PV.",
            &["5a", "5b"],
            true,
        ),
        // A component that is not on the diagram: at the node next to which
        // it is expected, with an empty path (architecture 8.1 and 19.2).
        missing(
            at_node("t3", ""),
            MissingKind::Component,
            "a bus with its nominal voltage",
            "T3",
            "Add a bus with its nominal voltage at the high-voltage terminals of T3.",
            &["5a", "5b"],
            true,
        ),
    ];
    let optional = vec![
        // The low side of the pickup tolerance has no default and is read
        // by Option 5b alone (architecture 14.2).
        missing(
            at_element("rpv", "pv-50", "pickupTolerance"),
            MissingKind::Value,
            "percent, or the no-trip multiple of a band",
            "51PV",
            "Enter the pickup tolerance of 50F to test Option 5b.",
            &["5b"],
            false,
        ),
        // A current transformer that is not wired to a relay input: at the
        // relay, at the input (architecture 19.2).
        missing(
            at_node("rpv", "component.inputs[2]"),
            MissingKind::Connection,
            "a CT wired to this input",
            "51PV",
            "Wire the current transformer of the second feeder to input I2 of 51PV: Option 5b is tested with the current of both feeders.",
            &["5b"],
            false,
        ),
    ];
    let incomplete = "Inputs of the element are missing.";
    e.options = vec![
        OptionResult {
            missing: required.clone(),
            ..option("5a", Availability::MissingInputs, incomplete)
        },
        OptionResult {
            missing: required.iter().chain(&optional).cloned().collect(),
            ..option("5b", Availability::MissingInputs, incomplete)
        },
    ];
    e.missing = required.into_iter().chain(optional).collect();
    elements.push(e);

    // ---- 52-INV: a low-voltage breaker with a non-adjustable trip unit ----
    let brk = Place {
        id: "brk-inv",
        name: "52-INV",
        kind: DeviceKind::TripUnit,
        derivation: Derivation {
            current_inputs: vec![reference_input(input("", "Trip unit sensor", ("brk-inv", "52-INV"), "", ""))],
            cut_device_ids: ids(&["brk-inv"]),
            behind_node_ids: ids(&["bess1"]),
            description: s("Behind breaker 52-INV is resource BESS1, fewer units than the generator zone of three-winding transformer T3 holds: generator side, asynchronous, row 10 of the application table."),
            ..rpv.derivation.clone()
        },
        application: Some(Application::AsyncGenerator),
        generation: Some(generation(GenerationType::Asynchronous, Vec::new(), vec![bess1()])),
    };
    for (id, label, function) in [
        ("tu-l", "L", F::TripUnitLongTime),
        ("tu-s", "S", F::TripUnitShortTime),
        ("tu-i", "I", F::TripUnitInstantaneous),
    ] {
        let mut e = brk.element(
            id,
            label,
            function,
            NonDirectional,
            Status::Excluded,
            StatusCode::Exclusion8,
        );
        // The settings of the trip unit are not entered. The options are
        // listed with what they lack, like those of any other element; none
        // of it is required, because the element is excluded without it
        // (architecture 15, rule 6).
        let no_settings = "The settings of the element are not entered.";
        let lacks = |path: &str, expects: &str, what: &str, needed_by: &[&str]| {
            missing(
                at_element("brk-inv", id, path),
                MissingKind::Value,
                expects,
                "52-INV",
                &format!("Enter {what} of {label} to have the option calculated for information."),
                needed_by,
                false,
            )
        };
        let pickup = lacks(
            "function.pickup.value",
            "a multiple of the sensor rating",
            "the pickup",
            &["5a", "5b"],
        );
        let mut for_5b = vec![pickup.clone()];
        if function != F::TripUnitInstantaneous {
            for_5b.push(lacks("function.curve", "time curve", "the curve", &["5b"]));
        }
        for_5b.push(lacks(
            "pickupTolerance",
            "percent, or the no-trip multiple of a band",
            "the pickup tolerance",
            &["5b"],
        ));
        for_5b.push(lacks(
            "timeTolerance",
            "percent and seconds",
            "the time tolerance",
            &["5b"],
        ));
        e.options = vec![
            OptionResult {
                missing: vec![pickup],
                ..option("5a", Availability::MissingInputs, no_settings)
            },
            OptionResult {
                missing: for_5b,
                ..option("5b", Availability::MissingInputs, no_settings)
            },
        ];
        e.exclusion = Some(claim(
            8,
            "The trip unit of 52-INV has no adjustable settings.",
            "Breaker data sheet DS-52-INV",
            ExclusionCheck::NotCheckable,
            "Stated on the trip unit; not verified by the tool.",
            true,
        ));
        e.diagnostics = vec![note(Severity::Info, DiagnosticCode::ExclusionNotVerified, &format!("Element {label} of 52-INV is excluded by the statement that the trip unit is non-adjustable; the tool cannot check it."), at_node("brk-inv", "component.tripUnit.nonAdjustable"))];
        elements.push(e);
    }

    elements.iter_mut().for_each(name_outcomes);
    elements.iter_mut().for_each(mark_least_restrictive);
    elements
}

// ---------------------------------------------------------------------------
// The evaluation sample: basis record, roll-ups and the whole
// ---------------------------------------------------------------------------

/// The place of a severity in a list of diagnostics.
fn by_severity(severity: Severity) -> u8 {
    match severity {
        Severity::Error => 0,
        Severity::Warning => 1,
        Severity::Info => 2,
    }
}

fn at_project_field(path: &str) -> InputRef {
    InputRef {
        target: RefTarget::Project,
        path: s(path),
        ..InputRef::default()
    }
}

/// The JSON name of a value of a closed set.
fn json_name<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|value| value.as_str().map(s))
        .unwrap_or_default()
}

/// Whether the cell of the element is a row written for another relay type
/// (architecture 9.2).
fn row_of_another_relay_type(element: &ElementResult) -> bool {
    use Application as A;
    use FunctionCode as F;
    let Some(application) = element.application else {
        return false;
    };
    if element.options.is_empty() {
        return false;
    }
    let interconnection = matches!(
        application,
        A::InterconnectionSync | A::InterconnectionAsync | A::InterconnectionHybrid
    );
    match element.function {
        F::DirectionalInstantaneous | F::DirectionalTimeOvercurrent
            if matches!(application, A::SyncGenerator | A::AsyncGenerator | A::Uat) =>
        {
            true
        }
        F::VoltageRestrained => !matches!(application, A::SyncGenerator | A::AsyncGenerator),
        F::VoltageControlled => matches!(application, A::GsuSync | A::GsuAsync | A::GsuHybrid),
        F::TripUnitLongTime | F::TripUnitShortTime | F::TripUnitInstantaneous => interconnection,
        F::Instantaneous | F::DirectionalInstantaneous => interconnection,
        _ => false,
    }
}

/// Whether the element converts a setting through a VT ratio that is
/// programmed otherwise than installed: a distance element on such a VT.
fn uses_mismatched_vt(element: &ElementResult) -> bool {
    element.function == FunctionCode::Distance
        && element
            .derivation
            .as_ref()
            .and_then(|derivation| derivation.voltage_input.as_ref())
            .is_some_and(|input| input.mismatch)
}

/// Whether the result of the element holds the parts of the run without its
/// override (architecture 16.4, result rule 3): the override is a statement
/// or an own evaluation, which change the status and nothing else, or it is
/// a calculation that rule 2 of architecture 16.1 decides, because a
/// required text is empty or `override-invalid` is raised, and that is
/// applied in no part.
fn holds_run_without_override(element: &ElementResult) -> bool {
    let Some(determined) = &element.override_result else {
        return false;
    };
    if determined.kind != OverrideKind::Calculation {
        return true;
    }
    let entered_number = determined.fields.iter().any(|entered| {
        matches!(
            entered.field,
            OverrideField::Load | OverrideField::VoltageKv
        )
    });
    let empty = |text: &String| text.trim().is_empty();
    empty(&determined.reason)
        || empty(&determined.by)
        || empty(&determined.date)
        || (entered_number && empty(&determined.reference))
        || element
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == DiagnosticCode::OverrideInvalid)
}

/// The keys of the entries that apply to an element by name: the choices
/// and the register entries by the tables of architecture 22.1 and 22.2,
/// read on what the sample states about the element; the selections made
/// through inputs by the table of 22.3; its own determinations; the
/// assumptions of the user that name it; and whatever its calculation
/// steps name. In no particular order.
///
/// With an override that needs a reason the entries are those of the result
/// the element holds (architecture 22, rule 9). Where that is the run
/// without the override, the register entry of the verdict is read from the
/// status of that run, which the element reports in `withoutOverride` and
/// not as its own status.
fn applied_keys(element: &ElementResult, study: &Project) -> Vec<String> {
    use StatusCode as C;
    use VoltageKind as V;
    if !element.enabled {
        return Vec::new();
    }
    let id = &element.element_id;
    let derivation = element.derivation.as_ref();
    let rule = derivation.and_then(|d| d.application_rule);
    let class = derivation.and_then(|d| d.location_class);
    let list =
        |ids_of: Option<&Vec<String>>| -> Vec<String> { ids_of.cloned().unwrap_or_default() };
    let behind = list(derivation.map(|d| &d.behind_node_ids));
    let cut = list(derivation.map(|d| &d.cut_device_ids));
    let on_t3 = derivation.is_some_and(|d| d.transformers.iter().any(|t| t.id == "t3"));
    let typical_x_over_r = derivation.is_some_and(|d| {
        d.transformers.iter().any(|t| {
            t.impedance
                .as_ref()
                .is_some_and(|z| z.source == ImpedanceSource::TypicalXOverR)
        })
    });
    let mismatch = (derivation.is_some_and(|d| d.current_inputs.iter().any(|i| i.mismatch))
        || uses_mismatched_vt(element))
        && !element.settings.is_empty();
    let run_without = holds_run_without_override(element);
    // An override that is not applied selects nothing.
    let application_selected = !run_without
        && element.override_result.as_ref().is_some_and(|o| {
            o.kind == OverrideKind::Calculation
                && o.fields
                    .iter()
                    .any(|f| f.field == OverrideField::Application)
        });
    let calculated: Vec<&OptionResult> = element
        .options
        .iter()
        .filter(|option| option.availability == Availability::Available)
        .collect();
    let named = |option: &OptionResult| {
        option
            .option
            .split('+')
            .next()
            .unwrap_or_default()
            .to_string()
    };
    let other_than = |excluded: &[&str]| {
        calculated
            .iter()
            .any(|option| !excluded.contains(&named(option).as_str()))
    };
    let any_calculated = !calculated.is_empty();
    let from_units = calculated.iter().any(|option| {
        !option.entered_criterion && !["3", "6", "13a", "13b"].contains(&named(option).as_str())
    });
    let kinds: Vec<VoltageKind> = calculated
        .iter()
        .filter_map(|option| option.voltage.as_ref().map(|v| v.kind))
        .collect();
    let voltage_is = |test: &dyn Fn(&VoltageBasis) -> bool| {
        calculated
            .iter()
            .any(|option| option.voltage.as_ref().is_some_and(test))
    };
    let two_winding = kinds.contains(&V::CalculatedTwoWinding);
    let option_5b = calculated.iter().any(|option| option.option == "5b");
    let restrained = element.function == FunctionCode::VoltageRestrained
        && calculated.iter().any(|option| option.restraint.is_some());
    let generation = element.generation.as_ref();
    let asynchronous = generation.is_some_and(|g| !g.asynchronous.is_empty());
    let synchronous = generation.is_some_and(|g| !g.synchronous.is_empty());
    let reactive = generation.is_some_and(|g| !g.reactive_devices.is_empty());
    // A verdict was formed by architecture 10.3 in the run whose parts the
    // result holds: the status of the element, or that of the run without
    // the override.
    let is_verdict = |status: Status| matches!(status, Status::Compliant | Status::NonCompliant);
    let verdict = is_verdict(element.status)
        || (run_without
            && element
                .override_result
                .as_ref()
                .is_some_and(|o| is_verdict(o.without_override.status)));

    let mut register: Vec<&str> = Vec::new();
    let mut add = |applies: bool, entries: &[&'static str]| {
        if applies {
            register.extend_from_slice(entries);
        }
    };
    add(
        !cut.is_empty(),
        &["switching-state-as-drawn", "uat-is-a-load"],
    );
    add(
        matches!(rule, Some(8..=11)) && !application_selected,
        &["application-by-ct-position"],
    );
    add(
        cut.iter().any(|ct| ct == "ct-g1n"),
        &["neutral-side-ct-measures-its-unit"],
    );
    add(
        matches!(
            element.status_code,
            C::LowSideUat | C::NoGeneratingUnitBehind
        ),
        &["outside-table-1-by-location"],
    );
    add(
        (element.status_code == C::DirectionalTowardGeneration
            && element.function != FunctionCode::Distance)
            || element.status_code == C::DirectionalAwayFromUat,
        &["outside-table-1-by-direction"],
    );
    add(asynchronous, &["larger-of-nameplate-and-reported-mva"]);
    add(
        asynchronous && from_units,
        &["asynchronous-criterion-at-rated-power-factor"],
    );
    add(
        reactive && from_units,
        &["reactive-devices-in-every-configuration"],
    );
    add(
        any_calculated
            && behind
                .iter()
                .any(|node| node.starts_with("uat") || node.starts_with("ld")),
        &["loads-not-subtracted"],
    );
    add(from_units, &["in-service-units-at-full-criterion"]);
    add(
        !element.configurations.is_empty(),
        &["most-restrictive-configuration-governs"],
    );
    add(
        voltage_is(&|v| v.nominal_kv.is_some() && v.kind != V::UatWindingNominal),
        &["nominal-voltage-is-system-nominal"],
    );
    add(
        voltage_is(&|v| !v.ratio_transformer_ids.is_empty()),
        &["no-ltc-unless-entered"],
    );
    add(
        two_winding || kinds.contains(&V::CalculatedThreeWinding),
        &[
            "calculated-voltage-per-unit-convention",
            "calculated-voltage-flow-of-the-zone",
        ],
    );
    add(
        voltage_is(&|v| v.method == Some(VoltageMethod::ExactClosedForm)),
        &["closed-form-calculated-voltage"],
    );
    add(on_t3, &["three-winding-star-equivalent"]);
    add(two_winding && typical_x_over_r, &["typical-x-over-r-curve"]);
    add(
        kinds.contains(&V::Simulated),
        &["simulation-at-real-power-basis"],
    );
    add(
        other_than(&["3", "5b", "6", "13a", "13b"]),
        &["limit-from-criterion-and-voltage"],
    );
    add(
        row_of_another_relay_type(element),
        &["row-of-nearest-relay-type"],
    );
    add(
        element.device_kind == DeviceKind::TripUnit && !element.options.is_empty(),
        &["trip-units-in-overcurrent-column"],
    );
    add(
        element.application == Some(Application::Uat) && element.uats.len() >= 2 && any_calculated,
        &["uat-limits-summed"],
    );
    add(
        any_calculated
            && element.uats.iter().any(|uat| {
                matches!(
                    uat.measurement,
                    MeasurementUse::Usable | MeasurementUse::NotUsable
                )
            }),
        &["uat-measurement-at-real-power-basis"],
    );
    add(
        any_calculated,
        &["strict-comparison", "time-delay-not-credited"],
    );
    add(verdict, &["verdict-by-any-met-option"]);
    add(other_than(&["5b"]), &["setting-compared-as-set"]);
    add(mismatch, &["installed-ratios-used"]);
    add(
        element.function == FunctionCode::Distance && any_calculated,
        &["distance-tested-along-load-ray"],
    );
    add(
        element.function == FunctionCode::Distance
            && matches!(
                class,
                Some(LocationClass::GeneratorSide | LocationClass::Interconnection)
            )
            && element.direction != Direction::TowardTransmission,
        &["distance-orientation-tested"],
    );
    add(restrained, &["restraint-multiplier-from-points"]);
    add(
        option_5b,
        &[
            "option-5b-test-at-tolerance-limits",
            "capability-in-multiples-of-basis-current",
        ],
    );
    // Every element of a relay whose preset is entered, and every element
    // whose test of Option 5b or check of Exclusion 6 or 7 read a curve of
    // an SEL or GE family (architecture 22.1). The sample shows both: the
    // elements of 11G1, and 51F of relay 51PV, which has no preset.
    add(
        study.nodes.iter().any(|node| {
            node.id == element.device_id
                && matches!(&node.component, Component::Relay(relay) if !relay.preset.trim().is_empty())
        }) || (curve_of_a_manufacturer(study, id) && reads_the_operating_time(element)),
        &["manufacturer-curve-constants"],
    );
    if let Some(exclusion) = &element.exclusion {
        add(
            matches!(exclusion.number, 1 | 2 | 4 | 5 | 8) && exclusion.effective,
            &["exclusions-claimed-not-verified"],
        );
        add(exclusion.number == 3, &["exclusion-3-check"]);
        add(exclusion.number == 6, &["exclusion-6-check"]);
        add(exclusion.number == 7, &["exclusion-7-check"]);
    }

    let mut keys: Vec<String> = register
        .iter()
        .map(|entry| format!("assumption:{entry}"))
        .collect();
    let mut name = |applies: bool, key: &str| {
        if applies {
            keys.push(s(key));
        }
    };
    name(restrained, "choice:restrained-overcurrent-voltage");
    name(option_5b, "choice:capability-sum");
    name(
        reactive
            && synchronous
            && element.configurations.iter().any(|configuration| {
                (configuration.in_service.iter()).all(|unit| unit.id != "pv1" && unit.id != "bess1")
            }),
        "choice:reactive-devices-with-synchronous",
    );
    name(
        rule == Some(6)
            && derivation.is_some_and(|d| d.split == Some(SplitOutcome::BothSidesReachGrid)),
        "choice:parallel-export-paths",
    );
    name(!element.uats.is_empty(), "input:transformer-role-uat");
    name(
        behind.iter().any(|node| node == "sst"),
        "input:transformer-role-other",
    );
    name(
        two_winding && typical_x_over_r,
        "input:impedance-resistance",
    );
    name(
        generation.is_some_and(|g| g.synchronous.iter().any(|unit| unit.elected_mw.is_some()))
            || element
                .uats
                .iter()
                .any(|uat| uat.associated_units.iter().any(|unit| unit.id == "g1")),
        "input:elected-mw",
    );
    name(
        generation.is_some_and(|g| {
            g.asynchronous
                .iter()
                .any(|unit| unit.reported_mva.is_some())
        }),
        "input:reported-mva",
    );
    name(
        kinds.contains(&V::Simulated),
        "input:simulation-bounds-every-configuration",
    );
    name(option_5b, "input:capability-curve-interpolation");
    name(mismatch, "input:installed-ratio-source");
    name(
        element.override_result.is_none() && element.elected_option.is_some(),
        &format!("elected:{id}"),
    );
    name(element.override_result.is_some(), &format!("override:{id}"));
    name(element.exclusion.is_some(), &format!("exclusion:{id}"));
    for assumption in &study.assumptions {
        name(
            assumption.applies_to.contains(id),
            &format!("user:{}", assumption.id),
        );
    }
    for step in element.options.iter().flat_map(|option| &option.steps) {
        for key in &step.basis {
            name(true, key);
        }
    }
    keys
}

fn user_entry(
    key: String,
    kind: BasisKind,
    title: &str,
    statement: &str,
    state: String,
    reference: &str,
    field: &str,
) -> BasisEntry {
    BasisEntry {
        key,
        kind,
        source: BasisSource::UserSelected,
        origin: crate::catalog::BasisOrigin::UserChoice,
        extends_table1: false,
        title: s(title),
        statement: s(statement),
        state,
        reference: s(reference),
        effect: None,
        how_to_change: s(field),
        by: String::new(),
        date: String::new(),
        applies_to: Vec::new(),
        note: None,
    }
}

/// A selection made through an input, with the texts of the catalogue.
fn input_entry(id: &str, state: &str, reference: &str) -> BasisEntry {
    let info = crate::catalog::basis_inputs()
        .into_iter()
        .find(|info| info.id == id)
        .expect("an input of the closed list");
    user_entry(
        format!("input:{id}"),
        BasisKind::InputSelection,
        &info.title,
        &info.statement,
        s(state),
        reference,
        &info.fields.join("; "),
    )
}

/// The determinations of the user for one element: its elected option
/// or its override, then its exclusion claim.
fn determination_entries(element: &ElementResult) -> Vec<BasisEntry> {
    let id = &element.element_id;
    let mut entries = Vec::new();
    if let Some(determined) = &element.override_result {
        let state = match determined.kind {
            OverrideKind::NotSubject => match &determined.statement_type {
                Some(statement) => format!("notSubject: {}", json_name(statement)),
                None => s("notSubject"),
            },
            OverrideKind::OwnEvaluation => s("ownEvaluation"),
            OverrideKind::Calculation => format!(
                "calculation: {}",
                determined
                    .fields
                    .iter()
                    .map(|entered| format!("{}={}", json_name(&entered.field), entered.entered))
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
        };
        entries.push(BasisEntry {
            by: determined.by.clone(),
            date: determined.date.clone(),
            ..user_entry(
                format!("override:{id}"),
                BasisKind::ElementOverride,
                "User's determination",
                &determined.reason,
                state,
                &determined.reference,
                "elementOverride",
            )
        });
    } else if let Some(elected) = &element.elected_option {
        // The election of 51T carries no reason; its author and date are
        // those of the record.
        entries.push(BasisEntry {
            by: s("A. Reviewer"),
            date: s("2026-02-03"),
            ..user_entry(
                format!("elected:{id}"),
                BasisKind::ElectedOption,
                "Elected option",
                "",
                elected.clone(),
                "",
                "elementOverride",
            )
        });
    }
    if let Some(exclusion) = &element.exclusion {
        let title = if exclusion.number == 8 {
            "Trip unit stated non-adjustable (Exclusion 8)"
        } else {
            "Exclusion claimed"
        };
        entries.push(user_entry(
            format!("exclusion:{id}"),
            BasisKind::Exclusion,
            title,
            &exclusion.justification,
            json_name(&exclusion.exclusion),
            &exclusion.evidence_reference,
            "exclusion",
        ));
    }
    entries
}

/// The roll-up of each relay and trip unit. Status and `by_override` are
/// written out; the test of the sample counts them again from the elements.
fn sample_devices(elements: &[ElementResult]) -> Vec<DeviceResult> {
    let device = |id: &str, manufacturer: &str, model: &str, status: Status, by_override: u32| {
        let own: Vec<&ElementResult> = elements
            .iter()
            .filter(|element| element.device_id == id)
            .collect();
        let mut inputs: Vec<InputUse> = Vec::new();
        for derivation in own.iter().filter_map(|element| element.derivation.as_ref()) {
            for used in derivation
                .current_inputs
                .iter()
                .chain(&derivation.voltage_input)
            {
                if !inputs.iter().any(|known| known.input_id == used.input_id) {
                    inputs.push(InputUse {
                        reference: false,
                        ..used.clone()
                    });
                }
            }
        }
        let name = own[0].device_name.clone();
        DeviceResult {
            device_id: s(id),
            device_name: name.clone(),
            kind: own[0].device_kind,
            manufacturer: s(manufacturer),
            model: s(model),
            responsible_entity: s("Sample Generation LLC"),
            settings_reference: format!("SS-{name} rev 2"),
            settings_file: format!("{name}_2025-05-01.rdb"),
            settings_revision: s("2"),
            settings_date: s("2025-05-01"),
            status: Some(status),
            by_override,
            element_ids: own
                .iter()
                .map(|element| element.element_id.clone())
                .collect(),
            inputs,
            tcc_plot: None,
        }
    };
    let mut devices = vec![
        device("rg1", "SEL", "SEL-700G", Status::NonCompliant, 1),
        device("rt1", "SEL", "SEL-787", Status::NonCompliant, 1),
        device("rl1", "SEL", "SEL-411L", Status::Compliant, 1),
        device("rl2", "SEL", "SEL-411L", Status::Incomplete, 1),
        device("rt2a", "GE", "T60", Status::NotSupported, 2),
        device("rg2", "GE", "G60", Status::NotSupported, 1),
        device("ru1", "SEL", "SEL-751", Status::NotSupported, 1),
        device("ru1l", "SEL", "SEL-751", Status::NotSupported, 0),
        device("ru2", "SEL", "SEL-751", Status::NonCompliant, 1),
        device("rst", "SEL", "SEL-751", Status::NotApplicable, 0),
        device("rg3", "SEL", "SEL-700G", Status::Incomplete, 0),
        device("rpv", "", "Feeder protection", Status::Incomplete, 0),
        device("brk-inv", "ABB", "Tmax T5 TMA", Status::Excluded, 0),
    ];
    // All time-current characteristics of 11G1 on one plot.
    devices[0].tcc_plot = Some(TccPlot {
        series: vec![
            series(
                "g1-51v:nominal",
                "51V",
                TccRole::Nominal,
                Some("g1-51v"),
                None,
                &[(43500.0, 100.0), (87000.0, 4.2)],
            ),
            series(
                "g1-51ol:nominal",
                "51OL",
                TccRole::Nominal,
                Some("g1-51ol"),
                None,
                &[(29000.0, 1000.0), (51662.0, 7.65)],
            ),
        ],
        markers: vec![marker(
            "Rated armature current of G1",
            TccMarkerRole::RatedCurrent,
            None,
            23698.0,
            None,
        )],
    });
    devices
}

/// The diagram nodes of the station that have something to show, in file
/// order: the counts are taken from the diagnostics and the missing inputs
/// located on each node.
fn sample_nodes(
    devices: &[DeviceResult],
    elements: &[ElementResult],
    study_level: &[Diagnostic],
) -> Vec<NodeResult> {
    const FILE_ORDER: &[&str] = &[
        "grid", "l1", "l2", "hv", "t1", "g1", "uat1", "aux1", "dg1", "t2a", "t2b", "g2", "uat2a",
        "uat2b", "uat2c", "ld2", "sst", "t3", "g3", "pv1", "bess1", "c1", "c2", "ct-g1n", "ct-t1",
        "ct-l1", "ct-l2", "ct-t2a", "ct-g2", "ct-g2b", "ct-u1", "ct-u1l", "ct-dg", "ct-u2",
        "ct-st", "ct-g3", "ct-pv", "vt-g1", "vt-hv", "rg1", "rt1", "rl1", "rl2", "rt2a", "rg2",
        "ru1", "ru1l", "ru2", "rst", "rg3", "rpv", "brk-inv",
    ];
    FILE_ORDER
        .iter()
        .filter_map(|id| {
            let on_node = |at: &Option<InputRef>| {
                at.as_ref()
                    .is_some_and(|at| at.node_id.as_deref() == Some(*id))
            };
            let located: Vec<&Diagnostic> = study_level
                .iter()
                .chain(elements.iter().flat_map(|element| &element.diagnostics))
                .filter(|diagnostic| on_node(&diagnostic.at))
                .collect();
            let count = |severity: Severity| {
                located
                    .iter()
                    .filter(|diagnostic| diagnostic.severity == severity)
                    .count() as u32
            };
            let missing: Vec<&MissingInput> = elements
                .iter()
                .flat_map(|element| &element.missing)
                .filter(|missing| missing.at.node_id.as_deref() == Some(*id))
                .collect();
            let status = devices
                .iter()
                .find(|device| device.device_id == *id)
                .and_then(|device| device.status);
            if located.is_empty() && missing.is_empty() && status.is_none() {
                return None;
            }
            let (errors, warnings, infos) = (
                count(Severity::Error),
                count(Severity::Warning),
                count(Severity::Info),
            );
            Some(NodeResult {
                node_id: s(id),
                worst_severity: if errors > 0 {
                    Some(Severity::Error)
                } else if warnings > 0 {
                    Some(Severity::Warning)
                } else if infos > 0 {
                    Some(Severity::Info)
                } else {
                    None
                },
                errors,
                warnings,
                infos,
                missing_required: missing.iter().filter(|missing| missing.required).count() as u32,
                missing_optional: missing.iter().filter(|missing| !missing.required).count() as u32,
                status,
            })
        })
        .collect()
}

/// An evaluation that holds every type and every variant of the result
/// contract at least once. It is written by hand, as the engine is to return
/// it once it calculates; `evaluate` returns no element result in this
/// build. It is not the evaluation of [`full_project`]: one relay cannot
/// show every status, so the sample has a station of its own, which exists
/// in these words only.
///
/// The station. Three blocks on a 345 kV bus with two export lines, L1 and
/// L2, to one grid.
/// - Block 1: synchronous unit G1 (903 MVA, 22 kV) on two-winding GSU
///   transformer T1, with unit auxiliary transformer UAT1 tapped at its
///   terminals. Relays 11G1 (neutral side of G1), 11T1 (low-voltage
///   terminals of T1; its CT is installed with another ratio than
///   programmed), 51U1 (high side of UAT1) and 51U1L (low side of UAT1).
///   A tie breaker, 52-TIE, between the auxiliary buses of blocks 1 and 2
///   is drawn open.
/// - Block 2: synchronous unit G2 on GSU transformers T2A and T2B in
///   parallel, whose ratios in service differ. Relays 11G2 (terminals of
///   G2), 11T2A (on T2A alone) and 51U2 (a feeder that supplies three unit
///   auxiliary transformers and a load).
/// - Block 3: synchronous unit G3, resources PV1 and BESS1 and statcom C1 on
///   three-winding transformer T3. G3 is driven by the heat of G1 and G2:
///   it runs only when at least one of them is in service, which is the one
///   dependence of the study. Relays 11G3 and 51PV and a low-voltage
///   breaker, 52-INV, with a non-adjustable trip unit. A second reactive
///   device, C2, is drawn without a connection: its one edge names a node
///   that is not in the project.
/// - Relays 21L1 and 21L2 on the export lines, whose voltage input is
///   programmed with another ratio than the VT of the 345 kV bus has, and
///   51ST on the station service transformer.
///
/// What is coherent. Every element result agrees in itself and with the
/// counts, the roll-ups and the basis record: the status with its code, the
/// override with the run without it, the keys of `basis` with the entries
/// and their `applies_to`. The operating configurations are those the rules
/// generate for the five units and the dependence of G3 (architecture 7):
/// the list of the states, the configurations of every element by its
/// relevant units and one outcome of every calculated option for each of
/// them; they are worked out by hand above [`configurations`]. The
/// study-level entries of the record (choices, configurations, register
/// texts, assumptions and notes of the user) are those `evaluate` forms
/// for [`sample_study`], and the fingerprint is that of this value. That
/// study holds no diagram, so what the engine reads from one is written
/// here: the name in `user:ua-1`, the names of the states and of the unit
/// in the reference of the entry `configurations`, and the breaker drawn
/// open in the entry of the switching state. Elements `g1-21` and `pv-51` are written out in
/// full; the others carry their options with one step each and one
/// representative setting. The numbers are plausible and consistent with
/// each other; they are not calculated by an engine and are no worked
/// example.
///
/// Two liberties. The reason `generation-behind-uat` is raised by the rules
/// on every enabled element of a study (architecture 16.3) and would leave
/// no other status to show. The sample shows it on element `u1l-51g` alone.
/// Element `pv-50` lists one missing input of every kind, each in a form of
/// architecture 17.3 and 19.2, to show the forms: it reports the connection
/// of CT-PV and a bus at T3 as missing although element `pv-51`, on the same
/// current transformer, is evaluated, and it names an input of 51PV that no
/// current transformer is wired to. A power connection that is not drawn
/// is no missing input (architecture 17.3, item 1) and is not among them.
pub fn full_evaluation() -> Evaluation {
    use crate::catalog::DiagnosticCode as D;
    let sheet = sample_study();
    let study = crate::evaluate(&sheet);
    let mut elements = sample_elements();

    // The missing inputs of an element are those of its options as well.
    for element in &mut elements {
        for option in &element.options {
            for needed in &option.missing {
                if !element.missing.contains(needed) {
                    element.missing.push(needed.clone());
                }
            }
        }
    }

    // A distance element on the 345 kV bus converts its reach through the
    // ratio of VT-HV, which is programmed otherwise than installed
    // (3000:1 installed, 2875:1 programmed; the source is stated).
    for element in elements
        .iter_mut()
        .filter(|element| uses_mismatched_vt(element) && !element.settings.is_empty())
    {
        for converted in &mut element.settings {
            if let Some(actual) = converted
                .actual_primary
                .as_ref()
                .filter(|actual| actual.unit == Unit::OhmPrimary)
            {
                converted.programmed_primary = Some(ohm_pri(actual.value * 2875.0 / 3000.0));
                converted.vt_mismatch = true;
            }
        }
        let mut mismatch = note(
            Severity::Warning,
            D::VtRatioMismatch,
            &format!("Input VY of {} is programmed 2875 and VT-HV is installed 345000:115. The installed ratio is used.", element.device_name),
            at_node(&element.device_id, "component.inputs[1].config.vtRatio"),
        );
        mismatch.related = vec![at_node("vt-hv", "component.ratioPrimary")];
        element.diagnostics.push(mismatch);
    }

    // The typical X/R curve ends at 500 MVA; T1 is read beyond it. Every
    // element whose calculated voltage uses that resistance says so.
    for element in elements.iter_mut() {
        if applied_keys(element, &sheet)
            .iter()
            .any(|key| key == "assumption:typical-x-over-r-curve")
        {
            element.diagnostics.push(note(
                Severity::Warning,
                D::TypicalXrOutOfRange,
                "The typical X/R of T1 is read at 903.00 MVA, outside 2.5 to 500 MVA. The value at 500 MVA is held.",
                at_node("t1", "component.impedance.entry.resistance"),
            ));
        }
    }

    // Diagnostics are listed by severity, Errors first, and within a
    // severity in the order raised (the order of lists of `result.rs`;
    // architecture 18, scope rule 1, for the Error).
    for element in elements.iter_mut() {
        element
            .diagnostics
            .sort_by_key(|diagnostic| by_severity(diagnostic.severity));
    }

    // The record, in its order: choices, configurations and register as the
    // engine forms them; the selections made through inputs; the
    // determinations per element; the assumptions of the user.
    let by_user = |entry: &&BasisEntry| entry.kind == BasisKind::UserAssumption;
    let mut record: Vec<BasisEntry> = study
        .basis
        .iter()
        .filter(|entry| !by_user(entry))
        .cloned()
        .collect();
    record.extend([
        input_entry("transformer-role-uat", "uat1=uat", ""),
        input_entry("transformer-role-other", "sst=other", ""),
        input_entry("impedance-resistance", "t1=typicalXOverR/ofaf", ""),
        input_entry(
            "elected-mw",
            "g1=710.00",
            "g1: MOD-025 test report 2024, 2024-08-14",
        ),
        input_entry(
            "reported-mva",
            "bess1=20.00",
            "bess1: Interconnection agreement, exhibit B, 2023-03-01",
        ),
        input_entry(
            "simulation-bounds-every-configuration",
            "t1-67.simulations[0]=all configurations",
            "t1-67.simulations[0]: Dynamic study DS-12, 2025-11-03, case Summer peak",
        ),
        input_entry(
            "capability-curve-interpolation",
            "pv1=logLog",
            "pv1: Inverter data sheet DS-PV-3",
        ),
        input_entry(
            "installed-ratio-source",
            "ct-t1=unverified; vt-hv=fieldVerified",
            "ct-t1: Drawing E-204 rev C; vt-hv: Commissioning report CR-7",
        ),
    ]);
    record.extend(
        elements
            .iter()
            .filter(|element| element.enabled)
            .flat_map(determination_entries),
    );
    record.extend(study.basis.iter().filter(by_user).cloned());

    // Which elements each entry applies to, and which entries each element
    // names (architecture 22, rules 7 and 8).
    let wanted: Vec<Vec<String>> = elements
        .iter()
        .map(|element| applied_keys(element, &sheet))
        .collect();
    for entry in &mut record {
        entry.applies_to = elements
            .iter()
            .zip(&wanted)
            .filter(|(_, keys)| keys.contains(&entry.key))
            .map(|(element, _)| element.element_id.clone())
            .collect();
        if entry.key == "user:ua-1" {
            // The names of what it applies to, as the engine writes them
            // from the diagram.
            entry.state = s("51U2F");
        }
        if entry.key == "assumption:switching-state-as-drawn" {
            // The tie breaker of the auxiliary buses is drawn open: the
            // state as drawn is then a selection of the user.
            entry.state = s("brk-tie");
            entry.source = BasisSource::UserSelected;
        }
    }
    // What was applied to no element is no part of the record, except a
    // choice that the user selected (architecture 22, items 1, 3 and 4).
    record.retain(|entry| match entry.kind {
        BasisKind::SoftwareAssumption | BasisKind::InputSelection => !entry.applies_to.is_empty(),
        BasisKind::Choice => {
            entry.source == BasisSource::UserSelected || !entry.applies_to.is_empty()
        }
        _ => true,
    });
    for element in elements.iter_mut().filter(|element| element.enabled) {
        element.basis = record
            .iter()
            .filter(|entry| {
                entry.applies_to.contains(&element.element_id)
                    || (entry.key == "configurations" && !element.configurations.is_empty())
                    || (entry.kind == BasisKind::UserAssumption && entry.applies_to.is_empty())
            })
            .map(|entry| entry.key.clone())
            .collect();
        element.extends_table1 = matches!(element.status, Status::Compliant | Status::NonCompliant)
            && record
                .iter()
                .any(|entry| entry.extends_table1 && element.basis.contains(&entry.key));
        for option in &mut element.options {
            option.basis = record
                .iter()
                .map(|entry| &entry.key)
                .filter(|key| option.steps.iter().any(|step| step.basis.contains(*key)))
                .cloned()
                .collect();
        }
    }

    let devices = sample_devices(&elements);
    // What concerns no element: the edge of C2, which names a node that is
    // not in the project (architecture 3.3 and 18, scope rule 3), then what
    // `evaluate` finds in the study. Errors first.
    let mut dangling = note(
        Severity::Error,
        D::EdgeDangling,
        "Edge e-c2 names node bus-c2, which is not in the project.",
        InputRef {
            target: RefTarget::Edge,
            edge_id: Some(s("e-c2")),
            path: s("to"),
            ..InputRef::default()
        },
    );
    dangling.related = vec![at_node("c2", "")];
    let mut diagnostics: Vec<Diagnostic> = std::iter::once(dangling)
        .chain(study.diagnostics)
        .filter(|diagnostic| diagnostic.code != D::EngineNotImplemented)
        .collect();
    diagnostics.sort_by_key(|diagnostic| by_severity(diagnostic.severity));
    let nodes = sample_nodes(&devices, &elements, &diagnostics);

    Evaluation {
        engine_version: s(crate::version()),
        standard: s(crate::STANDARD),
        schema_version: sheet.schema_version,
        input_fingerprint: crate::study_fingerprint(&sheet),
        project_info: sheet.info.clone(),
        study: sheet.study.clone(),
        configurations: configuration_basis(),
        summary: Summary {
            total: 38,
            compliant: 7,
            compliant_by_override: 2,
            non_compliant: 2,
            non_compliant_by_override: 1,
            incomplete: 3,
            not_supported: 4,
            entity_evaluated: 1,
            excluded: 10,
            not_applicable: 8,
            not_applicable_by_statement: 4,
            extended_beyond_table1: 3,
            disabled: 1,
        },
        devices,
        elements,
        nodes,
        basis: record,
        orphan_notes: study.orphan_notes,
        diagnostics,
    }
}
