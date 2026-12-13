use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Curriculum {
    pub education_types: Vec<EducationType>,
}

#[derive(Clone, Debug, Serialize)]
pub struct EducationType {
    pub key: &'static str,
    pub label: &'static str,
    pub ui_language: &'static str,
    pub stages: Vec<Stage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system: Option<&'static str>, // For international: "IGCSE", "IB", "American"
}

#[derive(Clone, Debug, Serialize)]
pub struct Stage {
    pub key: &'static str,
    pub label: &'static str,
    pub grades: Vec<Grade>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_age: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_age: Option<u8>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Grade {
    pub key: String,
    pub label: String,
    pub subjects: Vec<Subject>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub typical_age: Option<u8>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Subject {
    pub key: String,
    pub label: String,
    pub topics: Vec<Topic>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<&'static str>, // Emoji or icon identifier
}

#[derive(Clone, Debug, Serialize)]
#[serde(untagged)]
pub enum Topic {
    Simple(String),
    Detailed {
        title: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        difficulty: Option<u8>, // 1-5 scale
        #[serde(skip_serializing_if = "Option::is_none")]
        keywords: Option<Vec<String>>,
    },
}

pub fn curriculum() -> Curriculum {
    Curriculum {
        education_types: vec![
            general(),
            languages(),
            international(),
            experimental(),
            azhar(),
            stem(),
        ],
    }
}

pub fn get_curriculum_context(
    education_type: &str,
    grade_key: &str,
    subject_key: &str,
) -> Option<String> {
    let curriculum = curriculum();
    let education = curriculum
        .education_types
        .iter()
        .find(|education| education.key == education_type)?;
    let grade = education
        .stages
        .iter()
        .flat_map(|stage| stage.grades.iter().map(move |grade| (stage, grade)))
        .find(|(_, grade)| grade.key == grade_key)?;
    let subject = grade
        .1
        .subjects
        .iter()
        .find(|subject| subject.key == subject_key || subject.label == subject_key)?;

    let topics_str = subject
        .topics
        .iter()
        .map(|t| match t {
            Topic::Simple(title) => title.clone(),
            Topic::Detailed { title, .. } => title.clone(),
        })
        .collect::<Vec<_>>()
        .join(", ");

    Some(format!(
        "Education type: {} ({}). Stage: {}. Grade: {}. Subject: {}. Covered topics: {}.",
        education.key, education.label, grade.0.label, grade.1.label, subject.label, topics_str
    ))
}

fn general() -> EducationType {
    EducationType {
        key: "general",
        label: "تعليم عام",
        ui_language: "ar",
        system: None,
        stages: vec![
            Stage {
                key: "primary",
                label: "ابتدائي",
                min_age: Some(6),
                max_age: Some(11),
                grades: (1..=6)
                    .map(|grade| {
                        make_grade(
                            "general",
                            "primary",
                            grade,
                            &arabic_primary_label(grade),
                            Some(5 + grade),
                            general_primary_subjects(grade),
                        )
                    })
                    .collect(),
            },
            Stage {
                key: "prep",
                label: "إعدادي",
                min_age: Some(12),
                max_age: Some(14),
                grades: (1..=3)
                    .map(|grade| {
                        make_grade(
                            "general",
                            "prep",
                            grade,
                            &arabic_prep_label(grade),
                            Some(11 + grade),
                            general_prep_subjects(grade),
                        )
                    })
                    .collect(),
            },
            Stage {
                key: "secondary",
                label: "ثانوي",
                min_age: Some(15),
                max_age: Some(17),
                grades: general_secondary_grades(),
            },
        ],
    }
}

fn languages() -> EducationType {
    EducationType {
        key: "languages",
        label: "لغات",
        ui_language: "ar",
        system: None,
        stages: vec![
            Stage {
                key: "primary",
                label: "ابتدائي",
                min_age: Some(6),
                max_age: Some(11),
                grades: (1..=6)
                    .map(|grade| {
                        make_grade(
                            "languages",
                            "primary",
                            grade,
                            &arabic_primary_label(grade),
                            Some(5 + grade),
                            language_primary_subjects(grade),
                        )
                    })
                    .collect(),
            },
            Stage {
                key: "prep",
                label: "إعدادي",
                min_age: Some(12),
                max_age: Some(14),
                grades: (1..=3)
                    .map(|grade| {
                        make_grade(
                            "languages",
                            "prep",
                            grade,
                            &arabic_prep_label(grade),
                            Some(11 + grade),
                            language_prep_subjects(grade),
                        )
                    })
                    .collect(),
            },
            Stage {
                key: "secondary",
                label: "ثانوي",
                min_age: Some(15),
                max_age: Some(17),
                grades: language_secondary_grades(),
            },
        ],
    }
}

fn international() -> EducationType {
    EducationType {
        key: "international",
        label: "انترناشونال",
        ui_language: "en",
        system: Some("Mixed"),
        stages: vec![
            Stage {
                key: "primary-british",
                label: "Primary - British Cambridge",
                min_age: Some(6),
                max_age: Some(11),
                grades: (1..=6)
                    .map(|grade| {
                        make_grade(
                            "international",
                            "primary",
                            grade,
                            &format!("Grade {grade}"),
                            Some(5 + grade),
                            international_primary_subjects(grade),
                        )
                    })
                    .collect(),
            },
            Stage {
                key: "primary-american",
                label: "Primary - American Common Core",
                min_age: Some(6),
                max_age: Some(11),
                grades: (1..=6)
                    .map(|grade| {
                        make_grade(
                            "international",
                            "primary-american",
                            grade,
                            &format!("Grade {grade}"),
                            Some(5 + grade),
                            international_primary_subjects(grade),
                        )
                    })
                    .collect(),
            },
            Stage {
                key: "primary-ib",
                label: "Primary - IB PYP",
                min_age: Some(6),
                max_age: Some(11),
                grades: (1..=6)
                    .map(|grade| {
                        make_grade(
                            "international",
                            "primary-ib",
                            grade,
                            &format!("Grade {grade}"),
                            Some(5 + grade),
                            international_ib_primary_subjects(grade),
                        )
                    })
                    .collect(),
            },
            Stage {
                key: "middle-british",
                label: "Prep / Middle - British IGCSE Prep",
                min_age: Some(12),
                max_age: Some(14),
                grades: (7..=9)
                    .map(|grade| {
                        make_grade(
                            "international",
                            "middle-british",
                            grade,
                            &format!("Grade {grade}"),
                            Some(5 + grade),
                            international_middle_subjects(grade),
                        )
                    })
                    .collect(),
            },
            Stage {
                key: "middle-american",
                label: "Prep / Middle - American",
                min_age: Some(12),
                max_age: Some(14),
                grades: (7..=9)
                    .map(|grade| {
                        make_grade(
                            "international",
                            "middle-american",
                            grade,
                            &format!("Grade {grade}"),
                            Some(5 + grade),
                            international_middle_subjects(grade),
                        )
                    })
                    .collect(),
            },
            Stage {
                key: "middle-ib",
                label: "Prep / Middle - IB MYP",
                min_age: Some(12),
                max_age: Some(14),
                grades: (7..=9)
                    .map(|grade| {
                        make_grade(
                            "international",
                            "middle-ib",
                            grade,
                            &format!("Grade {grade}"),
                            Some(5 + grade),
                            international_ib_middle_subjects(grade),
                        )
                    })
                    .collect(),
            },
            Stage {
                key: "secondary-igcse",
                label: "Secondary - IGCSE / A-Level",
                min_age: Some(15),
                max_age: Some(17),
                grades: (10..=12)
                    .map(|grade| {
                        make_grade(
                            "international",
                            "secondary-igcse",
                            grade,
                            &format!("Grade {grade}"),
                            Some(5 + grade),
                            international_igcse_secondary_subjects(grade),
                        )
                    })
                    .collect(),
            },
            Stage {
                key: "secondary-american",
                label: "Secondary - American / AP",
                min_age: Some(15),
                max_age: Some(17),
                grades: (10..=12)
                    .map(|grade| {
                        make_grade(
                            "international",
                            "secondary-american",
                            grade,
                            &format!("Grade {grade}"),
                            Some(5 + grade),
                            international_american_secondary_subjects(grade),
                        )
                    })
                    .collect(),
            },
            Stage {
                key: "secondary-ib",
                label: "Secondary - IB Diploma",
                min_age: Some(16),
                max_age: Some(17),
                grades: (11..=12)
                    .map(|grade| {
                        make_grade(
                            "international",
                            "secondary-ib",
                            grade,
                            &format!("Grade {grade}"),
                            Some(5 + grade),
                            international_ib_secondary_subjects(grade),
                        )
                    })
                    .collect(),
            },
        ],
    }
}

fn experimental() -> EducationType {
    EducationType {
        key: "experimental",
        label: "تجريبي",
        ui_language: "ar",
        system: Some("Experimental"),
        stages: vec![
            Stage {
                key: "primary",
                label: "ابتدائي",
                min_age: Some(6),
                max_age: Some(11),
                grades: (1..=6)
                    .map(|grade| {
                        make_grade(
                            "experimental",
                            "primary",
                            grade,
                            &arabic_primary_label(grade),
                            Some(5 + grade),
                            experimental_primary_subjects(grade),
                        )
                    })
                    .collect(),
            },
            Stage {
                key: "prep",
                label: "إعدادي",
                min_age: Some(12),
                max_age: Some(14),
                grades: (1..=3)
                    .map(|grade| {
                        make_grade(
                            "experimental",
                            "prep",
                            grade,
                            &arabic_prep_label(grade),
                            Some(11 + grade),
                            experimental_prep_subjects(grade),
                        )
                    })
                    .collect(),
            },
            Stage {
                key: "secondary",
                label: "ثانوي",
                min_age: Some(15),
                max_age: Some(17),
                grades: experimental_secondary_grades(),
            },
        ],
    }
}

fn azhar() -> EducationType {
    EducationType {
        key: "azhar",
        label: "أزهري",
        ui_language: "ar",
        system: Some("Al-Azhar"),
        stages: vec![
            Stage {
                key: "primary",
                label: "ابتدائي أزهري",
                min_age: Some(6),
                max_age: Some(11),
                grades: (1..=6)
                    .map(|grade| {
                        make_grade(
                            "azhar",
                            "primary",
                            grade,
                            &arabic_primary_label(grade),
                            Some(5 + grade),
                            azhar_primary_subjects(grade),
                        )
                    })
                    .collect(),
            },
            Stage {
                key: "prep",
                label: "إعدادي أزهري",
                min_age: Some(12),
                max_age: Some(14),
                grades: (1..=3)
                    .map(|grade| {
                        make_grade(
                            "azhar",
                            "prep",
                            grade,
                            &arabic_prep_label(grade),
                            Some(11 + grade),
                            azhar_prep_subjects(grade),
                        )
                    })
                    .collect(),
            },
            Stage {
                key: "secondary",
                label: "ثانوي أزهري",
                min_age: Some(15),
                max_age: Some(17),
                grades: azhar_secondary_grades(),
            },
        ],
    }
}

fn stem() -> EducationType {
    EducationType {
        key: "stem",
        label: "STEM",
        ui_language: "ar",
        system: Some("Egypt STEM"),
        stages: vec![Stage {
            key: "secondary",
            label: "ثانوي STEM",
            min_age: Some(15),
            max_age: Some(17),
            grades: (1..=3)
                .map(|grade| {
                    make_grade(
                        "stem",
                        "secondary",
                        grade,
                        &format!("{} STEM", arabic_secondary_label(grade)),
                        Some(14 + grade),
                        stem_subjects(grade),
                    )
                })
                .collect(),
        }],
    }
}

fn make_grade(
    education_type: &str,
    stage: &str,
    number: u8,
    label: &str,
    typical_age: Option<u8>,
    subjects: Vec<Subject>,
) -> Grade {
    Grade {
        key: format!("{education_type}-{stage}-{number}"),
        label: label.to_string(),
        subjects,
        typical_age,
    }
}

fn make_custom_grade(
    key: &str,
    label: &str,
    typical_age: Option<u8>,
    subjects: Vec<Subject>,
) -> Grade {
    Grade {
        key: key.to_string(),
        label: label.to_string(),
        subjects,
        typical_age,
    }
}

fn subject(label: &str, icon: Option<&'static str>, topics: &[&str]) -> Subject {
    Subject {
        key: slug(label),
        label: label.to_string(),
        topics: topics
            .iter()
            .map(|topic| Topic::Simple((*topic).to_string()))
            .collect(),
        icon,
    }
}

fn slug(label: &str) -> String {
    label
        .to_lowercase()
        .replace(' ', "_")
        .replace(['/', '(', ')'], "")
}

fn arabic_primary_label(grade: u8) -> String {
    format!(
        "{} ابتدائي",
        match grade {
            1 => "الأول",
            2 => "الثاني",
            3 => "الثالث",
            4 => "الرابع",
            5 => "الخامس",
            _ => "السادس",
        }
    )
}

fn arabic_prep_label(grade: u8) -> String {
    format!(
        "{} إعدادي",
        match grade {
            1 => "الأول",
            2 => "الثاني",
            _ => "الثالث",
        }
    )
}

fn arabic_secondary_label(grade: u8) -> String {
    format!(
        "{} ثانوي",
        match grade {
            1 => "الأول",
            2 => "الثاني",
            _ => "الثالث",
        }
    )
}

fn general_primary_subjects(grade: u8) -> Vec<Subject> {
    vec![
        subject("رياضيات", Some("🔢"), primary_math_topics(grade)),
        subject("علوم", Some("🔬"), primary_science_topics(grade)),
        subject("لغة عربية", Some("📖"), primary_arabic_topics(grade)),
        subject("تربية دينية", Some("☪️"), religion_topics()),
        subject("دراسات اجتماعية", Some("🌍"), primary_social_topics(grade)),
        subject("لغة إنجليزية", Some("🇬🇧"), primary_english_topics(grade)),
        subject("تربية وطنية", Some("🇪🇬"), civics_topics()),
        subject("تربية فنية", Some("🎨"), art_topics()),
        subject("تربية موسيقية", Some("🎵"), music_topics()),
        subject("تربية رياضية", Some("🏃"), pe_topics()),
    ]
}

fn general_prep_subjects(grade: u8) -> Vec<Subject> {
    vec![
        subject("رياضيات", Some("🔢"), prep_math_topics(grade)),
        subject("فيزياء", Some("⚛️"), prep_physics_topics(grade)),
        subject("كيمياء", Some("🧪"), prep_chemistry_topics(grade)),
        subject("أحياء", Some("🧬"), prep_biology_topics(grade)),
        subject("لغة عربية", Some("📖"), prep_arabic_topics(grade)),
        subject("تربية دينية", Some("☪️"), religion_topics()),
        subject("تاريخ", Some("📜"), prep_history_topics(grade)),
        subject("جغرافيا", Some("🌍"), prep_geography_topics(grade)),
        subject("لغة إنجليزية", Some("🇬🇧"), prep_english_topics(grade)),
        subject("تربية وطنية", Some("🇪🇬"), civics_topics()),
        subject("تكنولوجيا", Some("💻"), technology_topics()),
        subject("تربية فنية", Some("🎨"), art_topics()),
    ]
}

fn general_secondary_grades() -> Vec<Grade> {
    vec![
        make_custom_grade(
            "general-secondary-1",
            "الأول ثانوي - مشترك",
            Some(15),
            general_secondary_common_subjects(1),
        ),
        make_custom_grade(
            "general-secondary-2-science",
            "الثاني ثانوي - مسار علمي",
            Some(16),
            general_secondary_science_subjects(2),
        ),
        make_custom_grade(
            "general-secondary-2-arts",
            "الثاني ثانوي - مسار أدبي",
            Some(16),
            general_secondary_arts_subjects(2),
        ),
        make_custom_grade(
            "general-secondary-3-science",
            "الثالث ثانوي - مسار علمي",
            Some(17),
            general_secondary_science_subjects(3),
        ),
        make_custom_grade(
            "general-secondary-3-arts",
            "الثالث ثانوي - مسار أدبي",
            Some(17),
            general_secondary_arts_subjects(3),
        ),
    ]
}

fn general_secondary_common_subjects(grade: u8) -> Vec<Subject> {
    vec![
        subject("رياضيات", Some("🔢"), secondary_math_topics(grade)),
        subject("فيزياء", Some("⚛️"), secondary_physics_topics(grade)),
        subject("كيمياء", Some("🧪"), secondary_chemistry_topics(grade)),
        subject("أحياء", Some("🧬"), secondary_biology_topics(grade)),
        subject("لغة عربية", Some("📖"), secondary_arabic_topics(grade)),
        subject("تربية دينية", Some("☪️"), religion_topics()),
        subject("تاريخ", Some("📜"), secondary_history_topics(grade)),
        subject("جغرافيا", Some("🌍"), secondary_geography_topics(grade)),
        subject("لغة إنجليزية", Some("🇬🇧"), secondary_english_topics(grade)),
        subject("تكنولوجيا", Some("💻"), technology_topics()),
        subject("تربية وطنية", Some("🇪🇬"), civics_topics()),
    ]
}

fn general_secondary_science_subjects(grade: u8) -> Vec<Subject> {
    vec![
        subject("رياضيات", Some("🔢"), secondary_math_topics(grade)),
        subject("فيزياء", Some("⚛️"), secondary_physics_topics(grade)),
        subject("كيمياء", Some("🧪"), secondary_chemistry_topics(grade)),
        subject("أحياء", Some("🧬"), secondary_biology_topics(grade)),
        subject("لغة عربية", Some("📖"), secondary_arabic_topics(grade)),
        subject("لغة إنجليزية", Some("🇬🇧"), secondary_english_topics(grade)),
        subject("تربية دينية", Some("☪️"), religion_topics()),
    ]
}

fn general_secondary_arts_subjects(grade: u8) -> Vec<Subject> {
    vec![
        subject("تاريخ", Some("📜"), secondary_history_topics(grade)),
        subject("جغرافيا", Some("🌍"), secondary_geography_topics(grade)),
        subject("فلسفة ومنطق", Some("🧠"), philosophy_topics()),
        subject("علم نفس واجتماع", Some("👥"), psychology_topics()),
        subject("لغة عربية", Some("📖"), secondary_arabic_topics(grade)),
        subject("لغة إنجليزية", Some("🇬🇧"), secondary_english_topics(grade)),
        subject("تربية دينية", Some("☪️"), religion_topics()),
    ]
}

fn language_primary_subjects(grade: u8) -> Vec<Subject> {
    vec![
        subject("Mathematics", Some("🔢"), primary_math_topics(grade)),
        subject("Science", Some("🔬"), primary_science_topics(grade)),
        subject("Arabic", Some("📖"), primary_arabic_topics(grade)),
        subject("Religion", Some("☪️"), religion_topics()),
        subject("Social Studies", Some("🌍"), primary_social_topics(grade)),
        subject(
            "English Language",
            Some("🇬🇧"),
            primary_english_topics(grade),
        ),
        subject("French / German", Some("🇫🇷"), second_language_topics()),
        subject("Art", Some("🎨"), art_topics()),
        subject("Music", Some("🎵"), music_topics()),
        subject("PE", Some("🏃"), pe_topics()),
    ]
}

fn language_prep_subjects(grade: u8) -> Vec<Subject> {
    vec![
        subject("Mathematics", Some("🔢"), prep_math_topics(grade)),
        subject("Physics", Some("⚛️"), prep_physics_topics(grade)),
        subject("Chemistry", Some("🧪"), prep_chemistry_topics(grade)),
        subject("Biology", Some("🧬"), prep_biology_topics(grade)),
        subject("Arabic", Some("📖"), prep_arabic_topics(grade)),
        subject("Religion", Some("☪️"), religion_topics()),
        subject("History", Some("📜"), prep_history_topics(grade)),
        subject("Geography", Some("🌍"), prep_geography_topics(grade)),
        subject("English Language", Some("🇬🇧"), prep_english_topics(grade)),
        subject("French / German", Some("🇫🇷"), second_language_topics()),
        subject("ICT / Computer Science", Some("💻"), ict_topics()),
        subject("Philosophy", Some("🧠"), philosophy_topics()),
    ]
}

fn language_secondary_grades() -> Vec<Grade> {
    vec![
        make_custom_grade(
            "languages-secondary-1",
            "الأول ثانوي - مشترك",
            Some(15),
            language_secondary_common_subjects(1),
        ),
        make_custom_grade(
            "languages-secondary-2-science",
            "الثاني ثانوي - Science Track",
            Some(16),
            language_secondary_science_subjects(2),
        ),
        make_custom_grade(
            "languages-secondary-2-arts",
            "الثاني ثانوي - Arts Track",
            Some(16),
            language_secondary_arts_subjects(2),
        ),
        make_custom_grade(
            "languages-secondary-3-science",
            "الثالث ثانوي - Science Track",
            Some(17),
            language_secondary_science_subjects(3),
        ),
        make_custom_grade(
            "languages-secondary-3-arts",
            "الثالث ثانوي - Arts Track",
            Some(17),
            language_secondary_arts_subjects(3),
        ),
    ]
}

fn language_secondary_common_subjects(grade: u8) -> Vec<Subject> {
    vec![
        subject("Mathematics", Some("🔢"), secondary_math_topics(grade)),
        subject("Physics", Some("⚛️"), secondary_physics_topics(grade)),
        subject("Chemistry", Some("🧪"), secondary_chemistry_topics(grade)),
        subject("Biology", Some("🧬"), secondary_biology_topics(grade)),
        subject("Arabic", Some("📖"), secondary_arabic_topics(grade)),
        subject("Religion", Some("☪️"), religion_topics()),
        subject("History", Some("📜"), secondary_history_topics(grade)),
        subject("Geography", Some("🌍"), secondary_geography_topics(grade)),
        subject(
            "English Language",
            Some("🇬🇧"),
            secondary_english_topics(grade),
        ),
        subject("ICT / Computer Science", Some("💻"), ict_topics()),
        subject("National Education", Some("🇪🇬"), civics_topics()),
        subject("French / German", Some("🇫🇷"), second_language_topics()),
    ]
}

fn language_secondary_science_subjects(grade: u8) -> Vec<Subject> {
    vec![
        subject("Mathematics", Some("🔢"), secondary_math_topics(grade)),
        subject("Physics", Some("⚛️"), secondary_physics_topics(grade)),
        subject("Chemistry", Some("🧪"), secondary_chemistry_topics(grade)),
        subject("Biology", Some("🧬"), secondary_biology_topics(grade)),
        subject("Arabic", Some("📖"), secondary_arabic_topics(grade)),
        subject(
            "English Language",
            Some("🇬🇧"),
            secondary_english_topics(grade),
        ),
        subject("Religion", Some("☪️"), religion_topics()),
        subject("French / German", Some("🇫🇷"), second_language_topics()),
    ]
}

fn language_secondary_arts_subjects(grade: u8) -> Vec<Subject> {
    vec![
        subject("History", Some("📜"), secondary_history_topics(grade)),
        subject("Geography", Some("🌍"), secondary_geography_topics(grade)),
        subject("Philosophy and Logic", Some("🧠"), philosophy_topics()),
        subject("Psychology and Sociology", Some("👥"), psychology_topics()),
        subject("Arabic", Some("📖"), secondary_arabic_topics(grade)),
        subject(
            "English Language",
            Some("🇬🇧"),
            secondary_english_topics(grade),
        ),
        subject("Religion", Some("☪️"), religion_topics()),
        subject("French / German", Some("🇫🇷"), second_language_topics()),
    ]
}

fn international_primary_subjects(grade: u8) -> Vec<Subject> {
    vec![
        subject(
            "Mathematics",
            Some("🔢"),
            international_primary_math_topics(grade),
        ),
        subject(
            "Science",
            Some("🔬"),
            international_primary_science_topics(grade),
        ),
        subject("English", Some("🇬🇧"), international_english_topics()),
        subject(
            "Arabic (second language)",
            Some("📖"),
            international_arabic_topics(),
        ),
        subject(
            "History",
            Some("📜"),
            international_primary_history_topics(),
        ),
        subject(
            "Geography",
            Some("🌍"),
            international_primary_geography_topics(),
        ),
        subject("ICT", Some("💻"), ict_topics()),
        subject("Art", Some("🎨"), art_topics()),
        subject("Music", Some("🎵"), music_topics()),
        subject("PE", Some("🏃"), pe_topics()),
        subject("PSHE", Some("🤝"), pshe_topics()),
    ]
}

fn international_ib_primary_subjects(grade: u8) -> Vec<Subject> {
    let mut subjects = international_primary_subjects(grade);
    subjects.push(subject("Units of Inquiry", Some("🔎"), ib_units_topics()));
    subjects
}

fn international_middle_subjects(grade: u8) -> Vec<Subject> {
    let mut subjects = vec![
        subject(
            "Mathematics",
            Some("🔢"),
            international_middle_math_topics(),
        ),
        subject("Science", Some("🔬"), international_middle_science_topics()),
        subject("English", Some("🇬🇧"), international_english_topics()),
        subject(
            "Arabic (second language)",
            Some("📖"),
            international_arabic_topics(),
        ),
        subject("Physics", Some("⚛️"), international_physics_topics()),
        subject("Chemistry", Some("🧪"), international_chemistry_topics()),
        subject("Biology", Some("🧬"), international_biology_topics()),
        subject("History", Some("📜"), international_history_topics()),
        subject("Geography", Some("🌍"), international_geography_topics()),
        subject("ICT", Some("💻"), ict_topics()),
        subject("Computer Science", Some("💻"), computer_science_topics()),
        subject("Drama", Some("🎭"), drama_topics()),
        subject("Art", Some("🎨"), art_topics()),
        subject("Music", Some("🎵"), music_topics()),
        subject("PE", Some("🏃"), pe_topics()),
        subject("PSHE", Some("🤝"), pshe_topics()),
    ];

    if grade == 9 {
        subjects.push(subject("Economics", Some("📈"), economics_topics()));
    }

    subjects
}

fn international_ib_middle_subjects(grade: u8) -> Vec<Subject> {
    let mut subjects = international_middle_subjects(grade);
    subjects.push(subject(
        "Individuals and Societies",
        Some("🌍"),
        humanities_topics(),
    ));
    subjects
}

fn international_igcse_secondary_subjects(_: u8) -> Vec<Subject> {
    vec![
        subject(
            "Mathematics",
            Some("🔢"),
            international_secondary_math_topics(),
        ),
        subject("English", Some("🇬🇧"), international_english_topics()),
        subject(
            "Arabic (second language)",
            Some("📖"),
            international_arabic_topics(),
        ),
        subject("Physics", Some("⚛️"), international_physics_topics()),
        subject("Chemistry", Some("🧪"), international_chemistry_topics()),
        subject("Biology", Some("🧬"), international_biology_topics()),
        subject("History", Some("📜"), international_history_topics()),
        subject("Geography", Some("🌍"), international_geography_topics()),
        subject("Economics", Some("📈"), economics_topics()),
        subject("Business Studies", Some("💼"), business_topics()),
        subject("Computer Science", Some("💻"), computer_science_topics()),
        subject("ICT", Some("🖥️"), ict_topics()),
    ]
}

fn international_american_secondary_subjects(grade: u8) -> Vec<Subject> {
    vec![
        subject(
            "Mathematics",
            Some("🔢"),
            international_secondary_math_topics(),
        ),
        subject("English", Some("🇬🇧"), international_english_topics()),
        subject(
            "Arabic (second language)",
            Some("📖"),
            international_arabic_topics(),
        ),
        subject("Biology", Some("🧬"), international_biology_topics()),
        subject("Chemistry", Some("🧪"), international_chemistry_topics()),
        subject("Physics", Some("⚛️"), international_physics_topics()),
        subject("History", Some("📜"), international_history_topics()),
        subject("Geography", Some("🌍"), international_geography_topics()),
        subject("Computer Science", Some("💻"), computer_science_topics()),
        subject("AP / Electives", Some("⭐"), ap_elective_topics(grade)),
    ]
}

fn international_ib_secondary_subjects(_: u8) -> Vec<Subject> {
    vec![
        subject(
            "Studies in Language and Literature",
            Some("📚"),
            ib_language_topics(),
        ),
        subject(
            "Language Acquisition",
            Some("🌐"),
            international_arabic_topics(),
        ),
        subject("Individuals and Societies", Some("🌍"), humanities_topics()),
        subject("Sciences", Some("🔬"), ib_science_topics()),
        subject(
            "Mathematics",
            Some("🔢"),
            international_secondary_math_topics(),
        ),
        subject("Arts", Some("🎨"), art_topics()),
        subject("Theory of Knowledge (TOK)", Some("🧠"), tok_topics()),
        subject("Extended Essay", Some("✍️"), extended_essay_topics()),
        subject("CAS", Some("🤝"), cas_topics()),
    ]
}

fn experimental_primary_subjects(grade: u8) -> Vec<Subject> {
    language_primary_subjects(grade)
}

fn experimental_prep_subjects(grade: u8) -> Vec<Subject> {
    language_prep_subjects(grade)
}

fn experimental_secondary_grades() -> Vec<Grade> {
    language_secondary_grades()
        .into_iter()
        .map(|mut grade| {
            grade.key = grade.key.replacen("languages-", "experimental-", 1);
            grade
        })
        .collect()
}

fn azhar_primary_subjects(grade: u8) -> Vec<Subject> {
    vec![
        subject("قرآن كريم", Some("📖"), quran_topics()),
        subject("لغة عربية", Some("📖"), primary_arabic_topics(grade)),
        subject("رياضيات", Some("🔢"), primary_math_topics(grade)),
        subject("علوم", Some("🔬"), primary_science_topics(grade)),
        subject("لغة إنجليزية", Some("🇬🇧"), primary_english_topics(grade)),
        subject("تربية فنية", Some("🎨"), art_topics()),
        subject("تربية رياضية", Some("🏃"), pe_topics()),
        subject("فقه", Some("☪️"), fiqh_topics()),
        subject("توحيد", Some("☪️"), tawheed_topics()),
        subject("سيرة", Some("📜"), seerah_topics()),
    ]
}

fn azhar_prep_subjects(grade: u8) -> Vec<Subject> {
    vec![
        subject("قرآن كريم", Some("📖"), quran_topics()),
        subject("فقه", Some("☪️"), fiqh_topics()),
        subject("تفسير", Some("📖"), tafsir_topics()),
        subject("حديث", Some("☪️"), hadith_topics()),
        subject("لغة عربية", Some("📖"), prep_arabic_topics(grade)),
        subject("نحو وصرف", Some("✍️"), nahw_sarf_topics()),
        subject("بلاغة", Some("📝"), rhetoric_topics()),
        subject("رياضيات", Some("🔢"), prep_math_topics(grade)),
        subject("فيزياء", Some("⚛️"), prep_physics_topics(grade)),
        subject("كيمياء", Some("🧪"), prep_chemistry_topics(grade)),
        subject("أحياء", Some("🧬"), prep_biology_topics(grade)),
        subject("لغة إنجليزية", Some("🇬🇧"), prep_english_topics(grade)),
        subject("تاريخ", Some("📜"), prep_history_topics(grade)),
        subject("جغرافيا", Some("🌍"), prep_geography_topics(grade)),
    ]
}

fn azhar_secondary_grades() -> Vec<Grade> {
    vec![
        make_custom_grade(
            "azhar-secondary-1",
            "الأول ثانوي أزهري - مشترك",
            Some(15),
            azhar_secondary_common_subjects(1),
        ),
        make_custom_grade(
            "azhar-secondary-2-science",
            "الثاني ثانوي أزهري - علمي",
            Some(16),
            azhar_secondary_science_subjects(2),
        ),
        make_custom_grade(
            "azhar-secondary-2-arts",
            "الثاني ثانوي أزهري - أدبي",
            Some(16),
            azhar_secondary_arts_subjects(2),
        ),
        make_custom_grade(
            "azhar-secondary-3-science",
            "الثالث ثانوي أزهري - علمي",
            Some(17),
            azhar_secondary_science_subjects(3),
        ),
        make_custom_grade(
            "azhar-secondary-3-arts",
            "الثالث ثانوي أزهري - أدبي",
            Some(17),
            azhar_secondary_arts_subjects(3),
        ),
    ]
}

fn azhar_secondary_common_subjects(grade: u8) -> Vec<Subject> {
    let mut subjects = azhar_secondary_religious_subjects();
    subjects.extend(general_secondary_common_subjects(grade));
    subjects
}

fn azhar_secondary_science_subjects(grade: u8) -> Vec<Subject> {
    let mut subjects = azhar_secondary_religious_subjects();
    subjects.extend(general_secondary_science_subjects(grade));
    subjects
}

fn azhar_secondary_arts_subjects(grade: u8) -> Vec<Subject> {
    let mut subjects = azhar_secondary_religious_subjects();
    subjects.extend(general_secondary_arts_subjects(grade));
    subjects
}

fn azhar_secondary_religious_subjects() -> Vec<Subject> {
    vec![
        subject("قرآن كريم", Some("📖"), quran_topics()),
        subject("فقه", Some("☪️"), fiqh_topics()),
        subject("تفسير", Some("📖"), tafsir_topics()),
        subject("حديث", Some("☪️"), hadith_topics()),
        subject("نحو وصرف", Some("✍️"), nahw_sarf_topics()),
        subject("بلاغة", Some("📝"), rhetoric_topics()),
    ]
}

fn stem_subjects(grade: u8) -> Vec<Subject> {
    vec![
        subject("Capstone Projects", Some("🔎"), capstone_topics()),
        subject(
            "Advanced Mathematics",
            Some("🔢"),
            secondary_math_topics(grade),
        ),
        subject("Physics", Some("⚛️"), secondary_physics_topics(grade)),
        subject("Chemistry", Some("🧪"), secondary_chemistry_topics(grade)),
        subject("Biology", Some("🧬"), secondary_biology_topics(grade)),
        subject("Earth Science", Some("🌍"), earth_science_topics()),
        subject("Engineering Design", Some("🛠️"), engineering_topics()),
        subject("Computer Science", Some("💻"), computer_science_topics()),
        subject("Research Skills", Some("✍️"), research_topics()),
        subject("Arabic", Some("📖"), secondary_arabic_topics(grade)),
        subject("English", Some("🇬🇧"), secondary_english_topics(grade)),
    ]
}

fn primary_math_topics(grade: u8) -> &'static [&'static str] {
    match grade {
        1 => &[
            "الأعداد حتى 100",
            "الجمع والطرح",
            "الأشكال",
            "الأنماط",
            "القياس",
        ],
        2 => &[
            "الأعداد حتى 1000",
            "إعادة التجميع",
            "الوقت",
            "النقود",
            "المجسمات",
        ],
        3 => &[
            "الضرب والقسمة",
            "الكسور",
            "المحيط",
            "قراءة البيانات",
            "المسائل الكلامية",
        ],
        4 => &[
            "الأعداد الكبيرة",
            "العوامل والمضاعفات",
            "الكسور العشرية",
            "المساحة",
            "الزوايا",
        ],
        5 => &[
            "عمليات الكسور",
            "النسبة",
            "الحجم",
            "الإحصاء",
            "المعادلات البسيطة",
        ],
        _ => &[
            "الأعداد الصحيحة",
            "النسب المئوية",
            "الهندسة",
            "الاحتمال",
            "المعادلات",
        ],
    }
}

fn primary_science_topics(grade: u8) -> &'static [&'static str] {
    match grade {
        1 => &["الحواس", "الكائنات الحية", "النباتات", "الحيوانات", "الطقس"],
        2 => &[
            "دورات الحياة",
            "خصائص المواد",
            "الماء والهواء",
            "الصوت والضوء",
            "الصحة",
        ],
        3 => &[
            "الجهاز الهضمي",
            "القوى والحركة",
            "التربة",
            "مصادر الطاقة",
            "التكيف",
        ],
        4 => &[
            "الأنظمة البيئية",
            "المغناطيسية",
            "الكهرباء",
            "حالات المادة",
            "الجهاز التنفسي",
        ],
        5 => &[
            "الجهاز الدوري",
            "الضوء والرؤية",
            "المخاليط",
            "الغذاء والطاقة",
            "التوازن البيئي",
        ],
        _ => &[
            "الخلايا",
            "القوى والطاقة",
            "النظام الشمسي",
            "تفاعلات بسيطة",
            "الصحة والوقاية",
        ],
    }
}

fn primary_arabic_topics(_: u8) -> &'static [&'static str] {
    &["القراءة", "الإملاء", "التعبير", "النحو الأساسي", "فهم المقروء"]
}

fn primary_social_topics(_: u8) -> &'static [&'static str] {
    &[
        "الأسرة والمجتمع",
        "الخريطة",
        "البيئة المحلية",
        "المحافظات",
        "رموز الوطن",
    ]
}

fn primary_english_topics(_: u8) -> &'static [&'static str] {
    &[
        "Letters and sounds",
        "Vocabulary",
        "Simple sentences",
        "Reading",
        "Short writing",
    ]
}

fn prep_math_topics(_: u8) -> &'static [&'static str] {
    &[
        "الجبر",
        "الهندسة",
        "النسبة والتناسب",
        "الإحصاء",
        "حل المسائل",
    ]
}

fn prep_physics_topics(_: u8) -> &'static [&'static str] {
    &["القوى والحركة", "الحرارة", "الكهرباء", "الطاقة", "الموجات"]
}

fn prep_chemistry_topics(_: u8) -> &'static [&'static str] {
    &[
        "تركيب المادة",
        "المخاليط",
        "المحاليل",
        "التفاعلات",
        "الجدول الدوري المبسط",
    ]
}

fn prep_biology_topics(_: u8) -> &'static [&'static str] {
    &[
        "الخلايا",
        "أجهزة الجسم",
        "التكاثر",
        "الوراثة المبسطة",
        "البيئة",
    ]
}

fn prep_arabic_topics(_: u8) -> &'static [&'static str] {
    &[
        "النحو",
        "النصوص",
        "القراءة المتحررة",
        "التعبير",
        "البلاغة التمهيدية",
    ]
}

fn prep_history_topics(_: u8) -> &'static [&'static str] {
    &[
        "تاريخ مصر",
        "الوطن العربي",
        "الحضارات القديمة",
        "العصور الوسطى",
        "مصادر تاريخية",
    ]
}

fn prep_geography_topics(_: u8) -> &'static [&'static str] {
    &[
        "الجغرافيا الطبيعية",
        "السكان",
        "الموارد الاقتصادية",
        "الخرائط",
        "المواطنة",
    ]
}

fn prep_english_topics(_: u8) -> &'static [&'static str] {
    &[
        "Grammar",
        "Reading comprehension",
        "Writing paragraphs",
        "Vocabulary",
        "Speaking",
    ]
}

fn secondary_math_topics(_: u8) -> &'static [&'static str] {
    &[
        "الجبر",
        "حساب المثلثات",
        "الهندسة",
        "الدوال",
        "الإحصاء والاحتمال",
    ]
}

fn secondary_physics_topics(_: u8) -> &'static [&'static str] {
    &[
        "الميكانيكا",
        "الكهرباء",
        "المغناطيسية",
        "الموجات",
        "الفيزياء الحديثة",
    ]
}

fn secondary_chemistry_topics(_: u8) -> &'static [&'static str] {
    &[
        "الروابط الكيميائية",
        "الاتزان",
        "الكيمياء العضوية",
        "الكهروكيمياء",
        "الحسابات الكيميائية",
    ]
}

fn secondary_biology_topics(_: u8) -> &'static [&'static str] {
    &[
        "الخلية",
        "الوراثة",
        "التكاثر",
        "التنسيق الهرموني",
        "علم البيئة",
    ]
}

fn secondary_arabic_topics(_: u8) -> &'static [&'static str] {
    &[
        "الأدب",
        "البلاغة",
        "النحو والصرف",
        "القراءة",
        "الكتابة التحليلية",
    ]
}

fn secondary_history_topics(_: u8) -> &'static [&'static str] {
    &[
        "تاريخ حديث",
        "تاريخ مصر الحديث",
        "تاريخ العالم",
        "مصادر تاريخية",
        "قضايا معاصرة",
    ]
}

fn secondary_geography_topics(_: u8) -> &'static [&'static str] {
    &[
        "جغرافيا طبيعية",
        "جغرافيا اقتصادية",
        "السكان والتنمية",
        "الخرائط ونظم المعلومات",
        "قضايا بيئية",
    ]
}

fn secondary_english_topics(_: u8) -> &'static [&'static str] {
    &[
        "Advanced grammar",
        "Essay writing",
        "Literature",
        "Reading skills",
        "Exam practice",
    ]
}

fn religion_topics() -> &'static [&'static str] {
    &["القيم", "العبادات", "السيرة", "الأخلاق", "تطبيقات حياتية"]
}

fn civics_topics() -> &'static [&'static str] {
    &[
        "المواطنة",
        "الحقوق والواجبات",
        "احترام القانون",
        "الهوية المصرية",
        "المشاركة",
    ]
}

fn art_topics() -> &'static [&'static str] {
    &[
        "الرسم والتكوين",
        "الألوان",
        "الأشغال الفنية",
        "تذوق الأعمال الفنية",
        "مشروعات تطبيقية",
    ]
}

fn music_topics() -> &'static [&'static str] {
    &[
        "الإيقاع",
        "الأناشيد",
        "الاستماع الموسيقي",
        "الآلات البسيطة",
        "التعبير الصوتي",
    ]
}

fn pe_topics() -> &'static [&'static str] {
    &[
        "اللياقة البدنية",
        "الألعاب الجماعية",
        "السلامة",
        "الحركة والتوازن",
        "العادات الصحية",
    ]
}

fn technology_topics() -> &'static [&'static str] {
    &[
        "المهارات الرقمية",
        "أمان الإنترنت",
        "التفكير الحاسوبي",
        "التطبيقات المكتبية",
        "مشروعات تكنولوجية",
    ]
}

fn philosophy_topics() -> &'static [&'static str] {
    &[
        "التفكير الناقد",
        "مبادئ المنطق",
        "القيم والأخلاق",
        "الفلسفة والحياة",
        "تحليل الحجج",
    ]
}

fn psychology_topics() -> &'static [&'static str] {
    &[
        "الشخصية",
        "التعلم والذاكرة",
        "العلاقات الاجتماعية",
        "المجتمع والثقافة",
        "مشكلات نفسية واجتماعية",
    ]
}

fn second_language_topics() -> &'static [&'static str] {
    &[
        "Basic vocabulary",
        "Everyday phrases",
        "Simple grammar",
        "Reading short texts",
        "Writing sentences",
    ]
}

fn pshe_topics() -> &'static [&'static str] {
    &[
        "Wellbeing",
        "Healthy relationships",
        "Personal safety",
        "Decision making",
        "Citizenship",
    ]
}

fn computer_science_topics() -> &'static [&'static str] {
    &[
        "Algorithms",
        "Programming",
        "Data representation",
        "Computational thinking",
        "Problem solving",
    ]
}

fn drama_topics() -> &'static [&'static str] {
    &[
        "Performance",
        "Role play",
        "Script reading",
        "Voice and movement",
        "Creative response",
    ]
}

fn economics_topics() -> &'static [&'static str] {
    &[
        "Needs and wants",
        "Markets",
        "Supply and demand",
        "Money",
        "Economic choices",
    ]
}

fn business_topics() -> &'static [&'static str] {
    &[
        "Business activity",
        "Marketing",
        "Finance basics",
        "Operations",
        "People in business",
    ]
}

fn humanities_topics() -> &'static [&'static str] {
    &[
        "History",
        "Geography",
        "Global issues",
        "Source analysis",
        "Human societies",
    ]
}

fn ib_units_topics() -> &'static [&'static str] {
    &[
        "Who we are",
        "Where we are in place and time",
        "How we express ourselves",
        "How the world works",
        "Sharing the planet",
    ]
}

fn ap_elective_topics(_: u8) -> &'static [&'static str] {
    &[
        "AP Biology",
        "AP Calculus",
        "AP Physics",
        "AP Psychology",
        "AP Economics",
    ]
}

fn ib_language_topics() -> &'static [&'static str] {
    &[
        "Text analysis",
        "Literature",
        "Writing",
        "Oral communication",
        "Comparative response",
    ]
}

fn ib_science_topics() -> &'static [&'static str] {
    &[
        "Biology",
        "Chemistry",
        "Physics",
        "Environmental systems",
        "Practical investigations",
    ]
}

fn tok_topics() -> &'static [&'static str] {
    &[
        "Knowledge questions",
        "Ways of knowing",
        "Areas of knowledge",
        "Claims and evidence",
        "Real-life situations",
    ]
}

fn extended_essay_topics() -> &'static [&'static str] {
    &[
        "Research question",
        "Academic sources",
        "Argument structure",
        "Referencing",
        "Reflection",
    ]
}

fn cas_topics() -> &'static [&'static str] {
    &[
        "Creativity",
        "Activity",
        "Service",
        "Reflection",
        "Project planning",
    ]
}

fn quran_topics() -> &'static [&'static str] {
    &["الحفظ", "التلاوة", "التجويد", "معاني الآيات", "المراجعة"]
}

fn fiqh_topics() -> &'static [&'static str] {
    &["العبادات", "الطهارة", "الصلاة", "المعاملات", "تطبيقات يومية"]
}

fn tawheed_topics() -> &'static [&'static str] {
    &[
        "العقيدة",
        "الإيمان",
        "أسماء الله الحسنى",
        "القيم",
        "أدلة عقلية مبسطة",
    ]
}

fn seerah_topics() -> &'static [&'static str] {
    &[
        "السيرة النبوية",
        "الصحابة",
        "المواقف التربوية",
        "الأخلاق",
        "العبر",
    ]
}

fn tafsir_topics() -> &'static [&'static str] {
    &[
        "معاني المفردات",
        "سبب النزول",
        "الدروس المستفادة",
        "ربط الآيات بالحياة",
        "التدبر",
    ]
}

fn hadith_topics() -> &'static [&'static str] {
    &[
        "حفظ الحديث",
        "معنى الحديث",
        "الراوي",
        "القيم العملية",
        "تطبيقات حياتية",
    ]
}

fn nahw_sarf_topics() -> &'static [&'static str] {
    &["الإعراب", "الجملة", "الأفعال", "المشتقات", "التصريف"]
}

fn rhetoric_topics() -> &'static [&'static str] {
    &[
        "التشبيه",
        "الاستعارة",
        "الكناية",
        "المحسنات البديعية",
        "تحليل النص",
    ]
}

fn capstone_topics() -> &'static [&'static str] {
    &[
        "Problem framing",
        "Research cycle",
        "Prototype design",
        "Data analysis",
        "Presentation",
    ]
}

fn earth_science_topics() -> &'static [&'static str] {
    &[
        "Earth systems",
        "Climate",
        "Resources",
        "Environmental change",
        "Maps and data",
    ]
}

fn engineering_topics() -> &'static [&'static str] {
    &[
        "Design process",
        "Constraints",
        "Testing",
        "Iteration",
        "Technical drawing",
    ]
}

fn research_topics() -> &'static [&'static str] {
    &[
        "Scientific method",
        "Data collection",
        "Source evaluation",
        "Report writing",
        "Citation",
    ]
}

fn international_english_topics() -> &'static [&'static str] {
    &[
        "Reading comprehension",
        "Writing",
        "Grammar",
        "Speaking and listening",
        "Literature",
    ]
}

fn ict_topics() -> &'static [&'static str] {
    &[
        "Digital literacy",
        "File management",
        "Internet safety",
        "Coding basics",
        "Data handling",
    ]
}

fn international_primary_math_topics(_: u8) -> &'static [&'static str] {
    &[
        "Number sense",
        "Addition and subtraction",
        "Fractions",
        "Measurement",
        "Geometry",
    ]
}

fn international_primary_science_topics(_: u8) -> &'static [&'static str] {
    &[
        "Living things",
        "Materials",
        "Forces",
        "Light and sound",
        "Earth and space",
    ]
}

fn international_primary_history_topics() -> &'static [&'static str] {
    &[
        "Family history",
        "Timelines",
        "Ancient Egypt",
        "Communities",
        "Historical sources",
    ]
}

fn international_primary_geography_topics() -> &'static [&'static str] {
    &[
        "Maps",
        "Local places",
        "Weather",
        "Natural environments",
        "Human environments",
    ]
}

fn international_middle_math_topics() -> &'static [&'static str] {
    &[
        "Algebra",
        "Ratio and proportion",
        "Geometry",
        "Statistics",
        "Problem solving",
    ]
}

fn international_middle_science_topics() -> &'static [&'static str] {
    &[
        "Scientific method",
        "Cells",
        "Energy",
        "Particles",
        "Ecosystems",
    ]
}

fn international_secondary_math_topics() -> &'static [&'static str] {
    &[
        "Algebra",
        "Functions",
        "Trigonometry",
        "Calculus foundations",
        "Statistics",
    ]
}

fn international_physics_topics() -> &'static [&'static str] {
    &[
        "Mechanics",
        "Electricity",
        "Waves",
        "Energy",
        "Atomic physics",
    ]
}

fn international_chemistry_topics() -> &'static [&'static str] {
    &[
        "Atomic structure",
        "Bonding",
        "Stoichiometry",
        "Organic chemistry",
        "Equilibria",
    ]
}

fn international_biology_topics() -> &'static [&'static str] {
    &["Cells", "Genetics", "Human biology", "Ecology", "Evolution"]
}

fn international_history_topics() -> &'static [&'static str] {
    &[
        "Modern world history",
        "Source analysis",
        "Conflict and change",
        "Government",
        "Case studies",
    ]
}

fn international_geography_topics() -> &'static [&'static str] {
    &[
        "Physical geography",
        "Human geography",
        "Development",
        "Climate",
        "Map skills",
    ]
}

fn international_arabic_topics() -> &'static [&'static str] {
    &[
        "Vocabulary",
        "Reading",
        "Writing short answers",
        "Grammar basics",
        "Everyday communication",
    ]
}
