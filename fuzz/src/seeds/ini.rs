//! INI seeds (`docs/formats/ini.md`): the shipped file's shape, comments, quoting, odd lines
//! and Windows-1252. The reader accepts any input, so every seed is valid.

use park_formats::ini::Ini;

use super::Seed;

pub fn accepts(data: &[u8]) -> bool {
    let parsed = Ini::from_bytes(data);
    Ini::parse(&parsed.to_text()) == parsed
}

pub fn seeds() -> Vec<Seed> {
    let texts: [(&str, &[u8]); 7] = [
        ("empty", b""),
        (
            "simpark-shape",
            b"[smacker]\r\npath=.\\data\r\n\r\n[spud]\r\nmain=.\\data\\main.spd\r\n\
              snd=.\\data\\snd.spd\r\n\r\n[TUTORIAL]\r\npath=C:\\GAMES\\tut.exe\r\n",
        ),
        ("comments", b"; top\n[A]\n;k=v\nk = v ; not a comment\n"),
        ("quotes-and-spaces", b"  [ Sec ] tail\n  key =  \"quoted\"  \nempty=\n=novalue\n"),
        ("stray-lines", b"before=section\n[s]\nno equals here\n[s]\nk=second\n[unclosed\nk=v"),
        ("paths", b"[p]\na=\\\\server\\share\nb=\\root\nc=..\\up\nd=d:rel\ne=data/x\n"),
        ("windows-1252", b"[s]\nk=caf\xe9 \x80 \x93q\x94\n"),
    ];
    texts.into_iter().map(|(name, text)| Seed::valid(name, text.to_vec())).collect()
}
