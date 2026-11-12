//! Разбор вывода игры.
//!
//! С настройкой логов от Mojang (а она нужна: в ней же закрыта уязвимость Log4Shell для
//! старых версий) игра пишет в stdout не строки, а XML-события на несколько строк:
//!
//! ```text
//! <log4j:Event logger="net.minecraft.client.Minecraft" timestamp="1700000000000" level="INFO" thread="Render thread">
//!   <log4j:Message><![CDATA[Setting user: Steve]]></log4j:Message>
//! </log4j:Event>
//! ```
//!
//! `LogParser` склеивает такое событие обратно в привычное `[Render thread/INFO]: Setting user: Steve`
//! и заодно достаёт уровень (INFO, WARN, ERROR…) — по нему интерфейс красит строки, а позже
//! на него будет опираться разбор крашей. Обычные строки проходят как есть.

use serde::Serialize;

/// Событие, которое так и не закрылось, не должно копиться в памяти бесконечно.
const MAX_EVENT_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
    Fatal,
}

impl Level {
    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "TRACE" => Level::Trace,
            "DEBUG" => Level::Debug,
            "INFO" => Level::Info,
            "WARN" => Level::Warn,
            "ERROR" => Level::Error,
            "FATAL" => Level::Fatal,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed {
    pub level: Option<Level>,
    /// Может быть многострочным: сообщение и стек исключения идут одним куском.
    pub text: String,
}

#[derive(Debug, Default)]
pub struct LogParser {
    /// Накопленные строки события, которое ещё не закрылось.
    event: Option<String>,
}

impl LogParser {
    /// Принимает очередную строку вывода (без перевода строки в конце).
    pub fn push(&mut self, line: &str) -> Option<Parsed> {
        match &mut self.event {
            Some(event) => {
                event.push('\n');
                event.push_str(line);
            }
            None if line.trim_start().starts_with("<log4j:Event") => {
                self.event = Some(line.to_string());
            }
            None => {
                return Some(Parsed {
                    level: level_of_plain_line(line),
                    text: line.to_string(),
                });
            }
        }

        let event = self.event.as_ref()?;
        if event.contains("</log4j:Event>") {
            let event = self.event.take()?;
            Some(parse_event(&event))
        } else if event.len() > MAX_EVENT_BYTES {
            self.finish()
        } else {
            None
        }
    }

    /// Вывод закончился. Если событие оборвалось на середине — отдаём, что успели накопить.
    pub fn finish(&mut self) -> Option<Parsed> {
        self.event.take().map(|text| Parsed { level: None, text })
    }
}

fn parse_event(xml: &str) -> Parsed {
    let head = xml.split_once('>').map_or(xml, |(head, _)| head);
    let level_name = attribute(head, "level").unwrap_or_default();
    let thread = attribute(head, "thread").unwrap_or_default();

    let mut text = format!(
        "[{thread}/{level_name}]: {}",
        cdata(xml, "log4j:Message").unwrap_or_default()
    );
    if let Some(throwable) = cdata(xml, "log4j:Throwable") {
        text.push('\n');
        text.push_str(throwable.trim_end());
    }
    Parsed {
        level: Level::parse(&level_name),
        text,
    }
}

/// Значение атрибута `name="..."` из открывающего тега.
fn attribute(head: &str, name: &str) -> Option<String> {
    let start = head.find(&format!(" {name}=\""))? + name.len() + 3;
    let end = start + head[start..].find('"')?;
    Some(unescape(&head[start..end]))
}

/// Содержимое `<tag><![CDATA[ ... ]]></tag>`.
fn cdata(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}><![CDATA[");
    let close = format!("]]></{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = start + xml[start..].rfind(&close)?;
    // Если в самом сообщении встретилось `]]>`, log4j разрывает CDATA на две части.
    Some(xml[start..end].replace("]]]]><![CDATA[>", "]]>"))
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// Версии без XML-настройки пишут `[12:00:00] [Client thread/WARN]: текст`.
fn level_of_plain_line(line: &str) -> Option<Level> {
    let head = &line[..line.find("]: ")?];
    Level::parse(&head[head.rfind('/')? + 1..])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(parser: &mut LogParser, text: &str) -> Vec<Parsed> {
        text.lines().filter_map(|line| parser.push(line)).collect()
    }

    #[test]
    fn xml_event_becomes_one_readable_line() {
        let mut parser = LogParser::default();
        let out = feed(
            &mut parser,
            r#"<log4j:Event logger="net.minecraft.client.Minecraft" timestamp="1700000000000" level="INFO" thread="Render thread">
  <log4j:Message><![CDATA[Setting user: Steve]]></log4j:Message>
</log4j:Event>"#,
        );
        assert_eq!(
            out,
            [Parsed {
                level: Some(Level::Info),
                text: "[Render thread/INFO]: Setting user: Steve".to_string(),
            }]
        );
    }

    #[test]
    fn throwable_and_multiline_message_are_kept() {
        let mut parser = LogParser::default();
        let out = feed(
            &mut parser,
            r#"<log4j:Event logger="a.b" timestamp="1" level="ERROR" thread="Worker-Main-1">
  <log4j:Message><![CDATA[Failed to load
second line]]></log4j:Message>
  <log4j:Throwable><![CDATA[java.lang.IllegalStateException: boom
	at a.b.C.d(C.java:10)
]]></log4j:Throwable>
</log4j:Event>"#,
        );
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].level, Some(Level::Error));
        assert_eq!(
            out[0].text,
            "[Worker-Main-1/ERROR]: Failed to load\nsecond line\njava.lang.IllegalStateException: boom\n\tat a.b.C.d(C.java:10)"
        );
    }

    #[test]
    fn several_events_and_plain_lines_in_a_row() {
        let mut parser = LogParser::default();
        let out = feed(
            &mut parser,
            r#"plain before
<log4j:Event logger="x" timestamp="1" level="WARN" thread="main">
  <log4j:Message><![CDATA[one]]></log4j:Message>
</log4j:Event>
<log4j:Event logger="x" timestamp="2" level="FATAL" thread="main"><log4j:Message><![CDATA[two]]></log4j:Message></log4j:Event>
plain after"#,
        );
        let texts: Vec<_> = out.iter().map(|parsed| parsed.text.as_str()).collect();
        assert_eq!(
            texts,
            [
                "plain before",
                "[main/WARN]: one",
                "[main/FATAL]: two",
                "plain after"
            ]
        );
        assert_eq!(out[1].level, Some(Level::Warn));
        assert_eq!(out[2].level, Some(Level::Fatal));
    }

    #[test]
    fn escapes_are_decoded() {
        let mut parser = LogParser::default();
        let out = feed(
            &mut parser,
            r#"<log4j:Event logger="x" timestamp="1" level="INFO" thread="Chunk &lt;1&gt; &amp; co">
  <log4j:Message><![CDATA[weird ]]]]><![CDATA[> text <b>&amp;</b>]]></log4j:Message>
</log4j:Event>"#,
        );
        assert_eq!(
            out[0].text,
            "[Chunk <1> & co/INFO]: weird ]]> text <b>&amp;</b>"
        );
    }

    #[test]
    fn plain_lines_get_a_level_when_it_is_visible() {
        let mut parser = LogParser::default();
        let level = |parser: &mut LogParser, line: &str| parser.push(line).unwrap().level;

        assert_eq!(
            level(
                &mut parser,
                "[12:00:00] [Client thread/WARN]: Missing sound"
            ),
            Some(Level::Warn)
        );
        assert_eq!(
            level(&mut parser, "[12:00:00] [main/ERROR] [FML]: with/slash"),
            None
        );
        assert_eq!(level(&mut parser, "Exception in thread \"main\""), None);
        assert_eq!(level(&mut parser, ""), None);
        assert_eq!(level(&mut parser, "url: http://a/b]: c"), None);
    }

    #[test]
    fn unfinished_event_is_flushed_at_the_end() {
        let mut parser = LogParser::default();
        assert!(
            feed(
                &mut parser,
                "<log4j:Event level=\"INFO\" thread=\"main\">\n  <log4j:Message><![CDATA[cut off"
            )
            .is_empty()
        );
        let rest = parser.finish().unwrap();
        assert_eq!(rest.level, None);
        assert!(rest.text.contains("cut off"));
        assert!(parser.finish().is_none());
    }

    #[test]
    fn runaway_event_does_not_grow_forever() {
        let mut parser = LogParser::default();
        assert!(
            parser
                .push("<log4j:Event level=\"INFO\" thread=\"main\">")
                .is_none()
        );
        let chunk = "x".repeat(64 * 1024);
        let mut flushed = None;
        for _ in 0..8 {
            if let Some(parsed) = parser.push(&chunk) {
                flushed = Some(parsed);
                break;
            }
        }
        assert!(flushed.is_some());
        // После сброса парсер снова принимает обычные строки.
        assert_eq!(parser.push("normal").unwrap().text, "normal");
    }
}
