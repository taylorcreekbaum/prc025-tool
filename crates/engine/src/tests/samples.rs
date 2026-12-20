//! A project and an evaluation that use every structure of the contract.
//! The values are plausible but they are test data, not a worked example.

use crate::catalog::{
    Assumption, AssumptionEffect, AssumptionOrigin, AssumptionTopic, DiagnosticCode,
    NotSupportedCode, StatusCode,
};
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
        by: s("A. Engineer"),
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

    Project {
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
                name: s("A. Engineer"),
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
                by: s("A. Engineer"),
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
        operating_configurations: vec![
            OperatingConfiguration {
                id: s("all"),
                name: s("All units"),
                in_service: vec![s("g1"), s("pv1")],
                basis: s("Normal operation"),
            },
            OperatingConfiguration {
                id: s("g1only"),
                name: s("G1 alone"),
                in_service: vec![s("g1")],
                basis: s("Night"),
            },
        ],
        assumptions: vec![
            UserAssumption {
                id: s("ua-1"),
                title: s("Station service transformer"),
                statement: s(
                    "SST supplies building services only and is not needed to keep G1 online.",
                ),
                applies_to: vec![s("sst"), s("e51u")],
                reference: s("One-line E-001, sheet 3"),
                by: s("A. Engineer"),
                date: s("2026-01-15"),
            },
            UserAssumption {
                id: s("ua-2"),
                statement: s("The capabilities are those of the 2025 submission."),
                by: s("A. Engineer"),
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
    }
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
                simulation(SimulationLocation::GeneratorBus, Some("all")),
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
            // A criterion and a voltage entered by the engineer.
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

fn q(value: f64, unit: Unit, text: &str) -> Quantity {
    Quantity {
        value,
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

/// An evaluation that uses every result structure.
pub fn full_evaluation() -> Evaluation {
    let project = full_project();
    let configuration = ConfigurationSummary {
        id: s("g1only"),
        name: s("G1 alone"),
        basis: s("Night"),
        in_service: vec![node_ref("g1", "G1")],
    };
    let input_use = InputUse {
        input_id: s("w2"),
        input_label: s("IW2"),
        sources: vec![node_ref("ct1", "CT1"), node_ref("ctn", "CTN")],
        installed_ratio: s("20000:5 wye"),
        programmed_ratio: s("5000:1"),
        mismatch: true,
        installed_unverified: false,
        effective_ratio: Some(q(4000.0, Unit::Dimensionless, "4000.0000")),
        reference: true,
        governs: true,
    };
    let diagnostic = Diagnostic {
        severity: Severity::Warning,
        code: DiagnosticCode::CtRatioMismatch,
        message: s("Input IW2 is programmed 5000:1 and CT1 is installed 20000:5."),
        at: Some(at_node("r1", "component.inputs[1].config.ctPrimaryA")),
        related: vec![at_node("ct1", "component.primaryA")],
    };
    let missing = MissingInput {
        at: at_node("uat", "component.maxMva"),
        kind: MissingKind::Value,
        port: None,
        expects: s("MVA, maximum nameplate rating"),
        node_name: s("UAT1"),
        description: s("Enter the maximum nameplate rating of UAT1."),
        needed_by: vec![s("13a")],
        required: true,
    };
    let step = CalcStep {
        symbol: s("V_gen"),
        description: s("Generator bus voltage"),
        formula: s("V_pu x V_nom x N"),
        substitution: s("0.99961 x 345 kV x (22 / 346.5)"),
        result: s("21.896 kV"),
        value: Some(21.896),
        angle_deg: None,
        unit: Some(Unit::Kv),
        reference: s("Table 1, Option 1b; Eq. (13)"),
    };
    let load = LoadPoint {
        p_mw: q(700.0, Unit::Mw, "700.00 MW"),
        q_mvar: q(1151.3, Unit::Mvar, "1151.33 Mvar"),
        s_mva: q(1347.4, Unit::Mva, "1347.43 MVA"),
        angle_deg: q(58.7, Unit::Degree, "58.70 deg"),
    };
    let restraint = RestraintOutcome {
        deciding: RestraintEvaluation::AtFullVoltage,
        full_restraint_kv: Some(q(23.0, Unit::Kv, "23.000 kV")),
        restraint_voltage_pu: Some(q(0.952, Unit::PerUnit, "0.95200 pu")),
        restraint_multiplier: Some(q(0.952, Unit::Dimensionless, "0.9520")),
        effective_pickup: Some(q(42840.0, Unit::APrimary, "42840 A")),
        pass_at_full_voltage: Some(true),
        pass_at_calculated_voltage: Some(true),
        margin_at_full_voltage: Some(q(10.1, Unit::Percent, "+10.1 %")),
        margin_at_calculated_voltage: Some(q(4.9, Unit::Percent, "+4.9 %")),
    };
    let option = OptionResult {
        option: s("1b"),
        precision_rank: 2,
        availability: Availability::Available,
        availability_reason: String::new(),
        missing: vec![missing.clone()],
        elected: false,
        governing: true,
        rows: crate::catalog::options()
            .into_iter()
            .filter(|o| o.id == "1b")
            .map(|o| Table1Row {
                option: o.id,
                application_text: o.application_text,
                relay_type_text: o.relay_type_text,
                bus_voltage_text: o.bus_voltage_text,
                setting_criteria_text: o.setting_criteria_text,
            })
            .collect(),
        all_units_only: false,
        configurations: vec![ConfigurationOutcome {
            configuration_id: s("g1only"),
            configuration_name: s("G1 alone"),
            in_service_behind: vec![s("g1")],
            in_service_through_transformer: vec![s("g1")],
            transformer_flows: vec![TransformerFlow {
                transformer: node_ref("gsu", "T1"),
                share: q(1.0, Unit::Dimensionless, "1.0000"),
                mw: q(710.0, Unit::Mw, "710.00 MW"),
                mvar: q(1151.3, Unit::Mvar, "1151.33 Mvar"),
            }],
            load: Some(load.clone()),
            voltage_kv: Some(q(21.896, Unit::Kv, "21.896 kV")),
            voltage_pu: Some(q(0.99961, Unit::PerUnit, "0.99961 pu")),
            limit: Some(q(0.3094, Unit::OhmPrimary, "0.3094 ohm pri")),
            pass: Some(true),
            margin_percent: Some(q(10.8, Unit::Percent, "+10.8 %")),
            restraint: Some(restraint.clone()),
            governing: true,
            calculated: true,
            note: String::new(),
        }],
        governing_configuration_id: Some(s("g1only")),
        voltage: Some(VoltageBasis {
            kind: VoltageKind::CalculatedTwoWinding,
            voltage_kv: Some(q(21.896, Unit::Kv, "21.896 kV")),
            per_unit: Some(q(0.99961, Unit::PerUnit, "0.99961 pu")),
            nominal_kv: Some(q(345.0, Unit::Kv, "345.000 kV")),
            nominal_source: Some(NominalSource::Bus),
            nominal_source_node: Some(node_ref("hvbus", "345 kV")),
            ratio_product: Some(q(22.0 / 346.5, Unit::Dimensionless, "0.0635")),
            ratio_transformer_ids: vec![s("gsu")],
            method: Some(VoltageMethod::ExactClosedForm),
            iterations: Some(0),
            parallel_group: Some(ParallelGroupUse {
                transformers: vec![node_ref("gsu", "T1"), node_ref("gsu2", "T2")],
                base_mva: q(903.0, Unit::Mva, "903.00 MVA"),
                r_pu: q(0.00115, Unit::PerUnit, "0.00115 pu"),
                x_pu: q(0.0607, Unit::PerUnit, "0.06070 pu"),
                ratio_transformer: node_ref("gsu", "T1"),
            }),
            simulation_reference: String::new(),
            text: s("0.99961 pu x 345 kV x 22/346.5"),
        }),
        load: Some(load),
        steps: vec![step.clone()],
        limit: Some(Limit {
            kind: LimitKind::MaxImpedance,
            primary: Some(q(0.3094, Unit::OhmPrimary, "0.3094 ohm pri")),
            secondary: Some(q(7.735, Unit::OhmSecondary, "7.735 ohm sec")),
            in_setting_unit: s("7.735 ohm sec"),
            load_angle_deg: Some(q(58.7, Unit::Degree, "58.70 deg")),
            max_reach_at_mta: Some(q(8.633, Unit::OhmSecondary, "8.633 ohm sec")),
            statement: s("The reach must be less than 8.633 ohm sec at 85.00 deg."),
        }),
        compared_setting: Some(s("reach")),
        pass: Some(true),
        margin_percent: Some(q(10.8, Unit::Percent, "+10.8 %")),
        restraint: Some(restraint),
        characteristic: Some(CharacteristicOutcome {
            operating_intervals: vec![ReachInterval {
                from: q(0.0, Unit::OhmSecondary, "0.000 ohm sec"),
                to: q(6.9, Unit::OhmSecondary, "6.900 ohm sec"),
            }],
            reach_at_load_angle: Some(q(6.9, Unit::OhmSecondary, "6.900 ohm sec")),
            orientation: Some(CharacteristicOrientation::AsEntered),
            clearance_percent: Some(q(1.6, Unit::Percent, "+1.6 %")),
            limiting_time_s: Some(q(10.0, Unit::Second, "10.0 s")),
            limiting_current: Some(q(2646.0, Unit::APrimary, "2646.0 A")),
            capability_arithmetic: Some(q(2646.0, Unit::APrimary, "2646.0 A")),
            capability_vector: Some(q(2610.0, Unit::APrimary, "2610.0 A")),
            text: s("Operates on the load-angle ray from 0 to 6.900 ohm sec."),
        }),
        assumptions: vec![s("b-voltage-example-per-unit")],
        notes: vec![s("The exact solution is used.")],
    };
    let element = ElementResult {
        device_id: s("r1"),
        device_name: s("87T"),
        device_kind: DeviceKind::Relay,
        element_id: s("e21"),
        element_label: s("21P1"),
        enabled: true,
        function: FunctionCode::Distance,
        function_text: s("21"),
        direction: Direction::TowardTransmission,
        trips_generator: true,
        setting_group: s("1"),
        status: Status::NotSupported,
        status_code: StatusCode::NotSupported,
        status_reason: s("The arrangement is outside the scope of the tool: a reason is not lifted."),
        derivation: Some(Derivation {
            current_inputs: vec![input_use.clone()],
            voltage_input: Some(InputUse {
                input_id: s("v"),
                input_label: s("VY"),
                sources: vec![node_ref("vt1", "VT1")],
                installed_ratio: s("24000:120 open delta"),
                programmed_ratio: s("200"),
                mismatch: false,
                installed_unverified: false,
                effective_ratio: None,
                reference: false,
                governs: false,
            }),
            cut_device_ids: vec![s("ct1"), s("ctn")],
            split: Some(SplitOutcome::Split),
            behind_node_ids: vec![s("j1"), s("g1"), s("uat"), s("aux")],
            grid_node_ids: vec![s("grid")],
            relay_location_node_ids: vec![s("ct1"), s("gsu")],
            location_class: Some(LocationClass::GeneratorSide),
            generation_type: Some(GenerationType::Synchronous),
            walks: vec![
                WalkEnd {
                    direction: WalkDirection::GridWard,
                    start_node_ids: vec![s("ct1"), s("gsu")],
                    end: WalkEndKind::TransformerTerminal,
                    ended_at: Some(node_ref("gsu", "T1")),
                    port: Some(s("lv")),
                    end_node_ids: vec![s("ct1"), s("gsu")],
                    passed: Vec::new(),
                },
                WalkEnd {
                    direction: WalkDirection::UnitWard,
                    start_node_ids: vec![s("ct1"), s("j1")],
                    end: WalkEndKind::Tap,
                    ended_at: None,
                    port: None,
                    end_node_ids: vec![s("j1"), s("g1"), s("uat")],
                    passed: vec![node_ref("cb1", "52G")],
                },
            ],
            on_gsu: Some(true),
            at_unit: Some(false),
            application_candidates: vec![Application::GsuSync],
            simulation_location: Some(SimulationLocation::GeneratorBus),
            applied_on_element: Some(node_ref("gsu", "T1")),
            nominal_kv: Some(q(22.0, Unit::Kv, "22.000 kV")),
            nominal_source: Some(node_ref("j1", "")),
            path_to_grid: vec![node_ref("gsu", "T1"), node_ref("line", "L1"), node_ref("hvbus", "345 kV"), node_ref("grid", "GRID")],
            transformers: vec![TransformerOnPath {
                id: s("gsu"),
                name: s("T1"),
                role: Some(TransformerRole::Gsu),
                relay_side_port: s("lv"),
                grid_side_port: s("hv"),
                relay_side_kv: Some(q(22.0, Unit::Kv, "22.000 kV")),
                grid_side_kv: Some(q(346.5, Unit::Kv, "346.500 kV")),
                ratio: Some(q(22.0 / 346.5, Unit::Dimensionless, "0.0635")),
                tap_basis: s("DETC on hv, in-service 346.5 kV"),
                in_ratio_chain: true,
                impedance: Some(ImpedanceUsed {
                    pair: s("hv-lv"),
                    base_mva: q(903.0, Unit::Mva, "903.00 MVA"),
                    r_pu: q(0.0023, Unit::PerUnit, "0.00230 pu"),
                    x_pu: q(0.1214, Unit::PerUnit, "0.12140 pu"),
                    x_over_r: Some(q(52.0, Unit::Dimensionless, "52.0000")),
                    source: ImpedanceSource::TypicalXOverR,
                    lookup_mva: Some(q(903.0, Unit::Mva, "903.00 MVA")),
                    out_of_range: true,
                    text: s("0.0023 + j0.1214 pu on 903 MVA"),
                }),
            }],
            description: s("Removing CT1 and CTN separates G1 from the grid."),
        }),
        application: Some(Application::SyncGenerator),
        application_source: ApplicationSource::UserOverride,
        application_basis: s("On the series path of the GSU low-voltage terminals; set to generating unit by the user."),
        uats: vec![UatUse {
            transformer: node_ref("uat", "UAT1"),
            role: Some(TransformerRole::Uat),
            max_mva: Some(q(60.0, Unit::Mva, "60.00 MVA")),
            rated_current: Some(q(1574.6, Unit::APrimary, "1574.6 A")),
            associated_units: vec![node_ref("g1", "G1")],
            associated_mw: Some(q(700.0, Unit::Mw, "700.0 MW")),
            measured_current: Some(q(1100.0, Unit::APrimary, "1100.0 A")),
            measurement_mw: Some(q(702.0, Unit::Mw, "702.0 MW")),
            measurement: MeasurementUse::Usable,
        }],
        generation: Some(GenerationBehind {
            generation_type: GenerationType::Hybrid,
            synchronous: vec![SyncUnitSummary {
                node_id: s("g1"),
                name: s("G1"),
                nameplate_mva: Some(q(903.0, Unit::Mva, "903.00 MVA")),
                rated_pf: Some(q(0.85, Unit::Dimensionless, "0.8500")),
                rated_kv: Some(q(22.0, Unit::Kv, "22.000 kV")),
                reported_mw: Some(q(700.0, Unit::Mw, "700.00 MW")),
                elected_mw: Some(q(710.0, Unit::Mw, "710.00 MW")),
                mw_basis: Some(q(710.0, Unit::Mw, "710.00 MW")),
                nameplate_mw: Some(q(767.55, Unit::Mw, "767.55 MW")),
                capability_reference: s("MOD-025 test report 2024"),
                capability_date: s("2024-08-14"),
                has_simulation: true,
            }],
            asynchronous: vec![AsyncUnitSummary {
                node_id: s("pv1"),
                name: s("PV1"),
                unit_mva: Some(q(2.5, Unit::Mva, "2.50 MVA")),
                unit_count: Some(20),
                rated_pf: Some(q(0.95, Unit::Dimensionless, "0.9500")),
                rated_kv: Some(q(0.6, Unit::Kv, "0.600 kV")),
                nameplate_mva: Some(q(50.0, Unit::Mva, "50.00 MVA")),
                reported_mva: Some(q(52.0, Unit::Mva, "52.00 MVA")),
                mva_basis: Some(q(52.0, Unit::Mva, "52.00 MVA")),
                capability_reference: s("Interconnection agreement, exhibit B"),
                capability_date: s("2023-03-01"),
                has_capability_curve: true,
            }],
            reactive_devices: vec![ReactiveSummary {
                node_id: s("cap"),
                name: s("C1"),
                kind: ReactiveKind::Statcom,
                rated_mvar: Some(q(12.0, Unit::Mvar, "12.00 Mvar")),
            }],
            reactive_devices_included: true,
            sync_mw: Some(q(710.0, Unit::Mw, "710.00 MW")),
            sync_nameplate_mw: Some(q(767.55, Unit::Mw, "767.55 MW")),
            async_mva: Some(q(52.0, Unit::Mva, "52.00 MVA")),
            reactive_device_mvar: Some(q(12.0, Unit::Mvar, "12.00 Mvar")),
        }),
        configurations: vec![configuration.clone()],
        inputs: vec![InputValue {
            name: s("GSU nameplate impedance"),
            symbol: s("Z_T"),
            value: q(12.14, Unit::Percent, "12.14 %"),
            at: Some(at_node("gsu", "component.impedance.entry.zPercent")),
            source_name: s("T1"),
            reference: s("Typical X/R, cooling class OFAF"),
        }],
        settings: vec![SettingInterpretation {
            id: s("reach"),
            at: at_element("r1", "e21", "function.reach"),
            role: SettingRole::Tested,
            quantity: s("Forward reach"),
            entered: s("diameter 8.5 ohm sec, offset -1.0 ohm sec"),
            relay_secondary: Some(q(7.5, Unit::OhmSecondary, "7.500 ohm sec")),
            angle_deg: Some(q(85.0, Unit::Degree, "85.00 deg")),
            actual_primary: Some(q(0.375, Unit::OhmPrimary, "0.3750 ohm pri")),
            programmed_primary: Some(q(0.3, Unit::OhmPrimary, "0.3000 ohm pri")),
            ct_mismatch: true,
            vt_mismatch: false,
            mismatch_unverified: false,
            steps: vec![step],
        }],
        options: vec![option],
        governing_option: Some(s("1b")),
        governing_basis: Some(GoverningBasis::LargestMargin),
        options_met: vec![s("1a"), s("1b")],
        elected_option: None,
        ratio_alternatives: vec![
            RatioAlternative {
                programmed_taken_for: Vec::new(),
                status: Status::Compliant,
                governing_option: Some(s("1b")),
                margin_percent: Some(q(4.9, Unit::Percent, "+4.9 %")),
            },
            RatioAlternative {
                programmed_taken_for: vec![s("w2")],
                status: Status::NonCompliant,
                governing_option: Some(s("1b")),
                margin_percent: Some(q(-18.9, Unit::Percent, "-18.9 %")),
            },
        ],
        not_supported: vec![NotSupportedReason {
            code: NotSupportedCode::ParallelGsu,
            text: s("The GSU transformers that serve the generator bus of this element have different ratios in service. The tool refers a voltage through one ratio."),
            way_forward: s("Draw them as one equivalent transformer and record this as an assumption, or set an override with the option and the voltage at the relay location."),
            related: vec![s("gsu"), s("gsu2")],
            lifted: false,
        }],
        exclusion: Some(ExclusionResult {
            exclusion: ExclusionId::E6,
            number: 6,
            text: s("Protection systems that detect generator overloads ..."),
            justification: s("Stator overload element."),
            evidence_reference: s("SS-87T rev 4, sheet 12"),
            check: ExclusionCheck::Failed,
            check_detail: s("Operates in 6.83 s at 218 % of rated armature current; at least 7 s is required."),
            supervised_element: Some(SupervisedElement {
                element_id: s("e21"),
                at: Some(InputRef {
                    target: RefTarget::Element,
                    node_id: Some(s("r1")),
                    element_id: Some(s("e21")),
                    edge_id: None,
                    path: String::new(),
                }),
                element_label: s("21P1"),
                device_id: s("r1"),
                device_name: s("87T"),
                valid: true,
                status: Some(Status::NotSupported),
                status_code: Some(StatusCode::NotSupported),
            }),
            effective: false,
        }),
        assumptions: vec![s("b-voltage-example-per-unit")],
        missing: vec![missing],
        rx_plot: Some(RxPlot {
            secondary_per_primary: Some(20.0),
            shapes: vec![RxShape {
                id: s("characteristic"),
                role: RxRole::Characteristic,
                option: None,
                closed: true,
                open_ended: false,
                points: vec![RxPoint { r: 0.0, x: 0.0 }, RxPoint { r: 0.03, x: 0.37 }],
            }],
            load_points: vec![RxLoadPoint {
                option: s("1b"),
                configuration_id: s("g1only"),
                r: 0.16,
                x: 0.26,
                operates: false,
                governing: true,
            }],
        }),
        tcc_plot: Some(TccPlot {
            series: vec![TccSeries {
                id: s("e51:nominal"),
                label: s("51P1"),
                role: TccRole::Nominal,
                element_id: Some(s("e51")),
                option: None,
                points: vec![TccPoint { current_a: 30000.0, time_s: 100.0 }, TccPoint { current_a: 60000.0, time_s: 5.0 }],
            }],
            markers: vec![TccMarker {
                label: s("2a limit"),
                role: TccMarkerRole::Limit,
                option: Some(s("2a")),
                current_a: 42991.0,
                time_s: None,
            }],
        }),
        diagnostics: vec![diagnostic.clone()],
    };

    Evaluation {
        engine_version: s("0.1.0"),
        standard: s("PRC-025-2"),
        schema_version: SCHEMA_VERSION,
        input_fingerprint: crate::study_fingerprint(&project),
        project_info: project.info.clone(),
        study: project.study.clone(),
        configurations: ConfigurationBasis {
            enumerated: false,
            max_enumerated_units: MAX_ENUMERATED_UNITS as u32,
            entered: vec![configuration],
        },
        summary: Summary {
            total: 1,
            not_supported: 1,
            disabled: 1,
            ..Summary::default()
        },
        devices: vec![DeviceResult {
            device_id: s("r1"),
            device_name: s("87T"),
            kind: DeviceKind::Relay,
            manufacturer: s("SEL"),
            model: s("SEL-787"),
            responsible_entity: s("Generator Owner"),
            settings_reference: s("SS-87T rev 4"),
            settings_file: s("87T_2025-05-01.rdb"),
            settings_revision: s("4"),
            settings_date: s("2025-05-01"),
            status: Some(Status::NotSupported),
            element_ids: vec![s("e21"), s("e21l")],
            inputs: vec![input_use],
            tcc_plot: None,
        }],
        elements: vec![element],
        nodes: vec![NodeResult {
            node_id: s("uat"),
            worst_severity: Some(Severity::Warning),
            errors: 0,
            warnings: 1,
            infos: 2,
            missing_required: 1,
            missing_optional: 0,
            status: None,
        }],
        assumptions: vec![Assumption {
            id: s("b-voltage-example-per-unit"),
            topic: AssumptionTopic::Voltage,
            title: s("Per-unit convention of the calculated voltage"),
            statement: s("Sample entry for the round-trip test."),
            origin: AssumptionOrigin::StandardWorkedExample,
            reference: s("PRC-025-2, Example Calculations, Option 1b"),
            effect: AssumptionEffect::Conservative,
            extends_table1: false,
            how_to_change: s("Cannot be changed."),
        }],
        diagnostics: vec![Diagnostic {
            severity: Severity::Info,
            code: DiagnosticCode::UnitNeverInService,
            message: s("PV1 is in service in no operating configuration."),
            at: Some(InputRef {
                target: RefTarget::Project,
                path: s("operatingConfigurations"),
                ..InputRef::default()
            }),
            related: Vec::new(),
        }],
    }
}
