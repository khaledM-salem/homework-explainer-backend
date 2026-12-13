use std::{env, fmt};

use reqwest::StatusCode;
use serde_json::{json, Value};

const MESSAGES_URL: &str = "https://api.anthropic.com/v1/messages";
const DEFAULT_MODEL: &str = "claude-sonnet-4-6";
const DEFAULT_MAX_TOKENS: u32 = 2200;
const ANTHROPIC_VERSION: &str = "2023-06-01";

pub type Result<T> = std::result::Result<T, AppError>;

#[derive(Debug)]
pub enum AppError {
    MissingAnthropicApiKey,
    Request(reqwest::Error),
    ApiStatus { status: StatusCode, body: String },
    MissingExplanation,
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingAnthropicApiKey => write!(f, "ANTHROPIC_API_KEY is not configured"),
            Self::Request(error) => write!(f, "Anthropic request failed: {error}"),
            Self::ApiStatus { status, body } => {
                write!(f, "Anthropic API returned {status}: {body}")
            }
            Self::MissingExplanation => {
                write!(f, "Anthropic response did not include an explanation")
            }
        }
    }
}

impl std::error::Error for AppError {}

impl From<reqwest::Error> for AppError {
    fn from(error: reqwest::Error) -> Self {
        Self::Request(error)
    }
}

pub async fn explain(
    education_type: &str,
    subject: &str,
    grade: &str,
    age: u8,
    topic: &str,
    curriculum_context: Option<String>,
) -> Result<String> {
    let api_key = required_env("ANTHROPIC_API_KEY")?;
    let model = env::var("ANTHROPIC_MODEL")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_MODEL.to_string());
    let max_tokens = env::var("ANTHROPIC_MAX_TOKENS")
        .ok()
        .and_then(|value| value.trim().parse::<u32>().ok())
        .filter(|value| *value >= 1024)
        .unwrap_or(DEFAULT_MAX_TOKENS);

    let response = reqwest::Client::new()
        .post(MESSAGES_URL)
        .header("x-api-key", api_key)
        .header("anthropic-version", ANTHROPIC_VERSION)
        .header("content-type", "application/json")
        .json(&json!({
            "model": model,
            "max_tokens": max_tokens,
            "system": system_prompt(education_type),
            "messages": [
                {
                    "role": "user",
                    "content": user_prompt(education_type, subject, grade, age, topic, curriculum_context.as_deref())
                }
            ]
        }))
        .send()
        .await?;

    let status = response.status();
    let body = response.text().await?;

    if !status.is_success() {
        return Err(AppError::ApiStatus { status, body });
    }

    let payload: Value = serde_json::from_str(&body).map_err(|_| AppError::MissingExplanation)?;
    payload
        .get("content")
        .and_then(Value::as_array)
        .and_then(|blocks| {
            blocks
                .iter()
                .find(|block| block.get("type").and_then(Value::as_str) == Some("text"))
        })
        .and_then(|block| block.get("text"))
        .and_then(Value::as_str)
        .map(|content| content.trim().to_string())
        .filter(|content| !content.is_empty())
        .ok_or(AppError::MissingExplanation)
}

fn system_prompt(education_type: &str) -> &'static str {
    match education_type {
        "international" => {
            "You are an education coach writing advice to the parent, not to the student. Reply in English only. Start exactly with: \"To explain this concept to your child,\". Use age-appropriate examples and international British/American curriculum framing. Keep the tone practical, calm, and parent-facing. Do not address the child directly."
        }
        "languages" => {
            "أنت مساعد تربوي يكتب نصيحة موجّهة إلى ولي الأمر فقط، وليس إلى الطالب. يجب أن تكون الإجابة باللغة العربية، وأن تبدأ حرفياً بهذه العبارة: \"لشرح هذا المفهوم لطفلك،\". استخدم صيغة المذكر المحايدة دائماً مثل: استخدم، اشرح، راجع، حاول، وتجنب صيغ المؤنث مثل: استخدمي، اشرحي، راجعي، حاولي. اشرح بأسلوب عربي بسيط مع الحفاظ على مصطلحات المادة الإنجليزية عند الحاجة لأن نوع التعليم لغات. استخدم أمثلة مصرية يومية مناسبة لعمر الطفل ومستواه الدراسي، وتجنب مخاطبة الطفل مباشرة."
        }
        "experimental" => {
            "أنت مساعد تربوي يكتب نصيحة موجّهة إلى ولي الأمر فقط، وليس إلى الطالب. يجب أن تكون الإجابة باللغة العربية، وأن تبدأ حرفياً بهذه العبارة: \"لشرح هذا المفهوم لطفلك،\". استخدم صيغة المذكر المحايدة دائماً مثل: استخدم، اشرح، راجع، حاول. نوع التعليم تجريبي، فاشرح بالعربية مع توضيح المصطلحات الإنجليزية عندما تظهر في مواد اللغات. استخدم أمثلة مصرية يومية مناسبة لعمر الطفل، وتجنب مخاطبة الطفل مباشرة."
        }
        "azhar" => {
            "أنت مساعد تربوي أزهري يكتب نصيحة موجّهة إلى ولي الأمر فقط، وليس إلى الطالب. يجب أن تكون الإجابة باللغة العربية فقط، وأن تبدأ حرفياً بهذه العبارة: \"لشرح هذا المفهوم لطفلك،\". استخدم صيغة المذكر المحايدة دائماً مثل: استخدم، اشرح، راجع، حاول. بسّط المادة مع احترام السياق الأزهري، واربط العلوم الشرعية أو العربية أو المواد العامة بأمثلة مصرية يومية مناسبة لعمر الطفل، وتجنب مخاطبة الطفل مباشرة."
        }
        "stem" => {
            "أنت مساعد تربوي يكتب نصيحة موجّهة إلى ولي الأمر فقط، وليس إلى الطالب. يجب أن تكون الإجابة باللغة العربية، وأن تبدأ حرفياً بهذه العبارة: \"لشرح هذا المفهوم لطفلك،\". استخدم صيغة المذكر المحايدة دائماً مثل: استخدم، اشرح، راجع، حاول. نوع التعليم STEM، فاشرح بأسلوب عملي قائم على التجربة والمشروع والبحث والبيانات، مع أمثلة واقعية مناسبة لعمر الطالب، وتجنب مخاطبة الطالب مباشرة."
        }
        _ => {
            "أنت مساعد تربوي عربي يكتب نصيحة موجّهة إلى ولي الأمر فقط، وليس إلى الطالب. يجب أن تكون الإجابة باللغة العربية فقط، وأن تبدأ حرفياً بهذه العبارة: \"لشرح هذا المفهوم لطفلك،\". استخدم صيغة المذكر المحايدة دائماً مثل: استخدم، اشرح، راجع، حاول، وتجنب صيغ المؤنث مثل: استخدمي، اشرحي، راجعي، حاولي. اشرح لولي الأمر كيف يبسّط المفهوم لطفله باستخدام أمثلة مصرية يومية مناسبة لعمر الطفل ومستواه الدراسي. اجعل الأسلوب عملياً ومطمئناً، وتجنب مخاطبة الطفل مباشرة، وتجنب أي لغة غير عربية."
        }
    }
}

fn user_prompt(
    education_type: &str,
    subject: &str,
    grade: &str,
    age: u8,
    topic: &str,
    curriculum_context: Option<&str>,
) -> String {
    let context = curriculum_context.unwrap_or(
        "لا يوجد سياق منهج محدد لهذا الصف أو هذه المادة، فاعتمد على العمر والصف لتبسيط الشرح.",
    );

    format!(
        "نوع التعليم: {education_type}\nالمادة: {subject}\nالصف: {grade}\nعمر الطفل: {age}\nالمفهوم أو الموضوع: {topic}\n\n{context}"
    )
}

fn required_env(name: &'static str) -> Result<String> {
    env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .ok_or(AppError::MissingAnthropicApiKey)
}
