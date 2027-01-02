//! The types of file in the Save as window.
use super::*;

/// What each type is called, and its extensions. The first one is added to a name
/// without any.
#[rustfmt::skip]
const KINDS: &[(&str, &str)] = &[
    ("普通文本文件", "txt"),
    ("Flash ActionScript 文件", "as mx"),
    ("Ada 文件", "ada ads adb"),
    ("汇编语言源文件", "asm"),
    ("ASN.1 文件", "mib"),
    ("ASP 脚本文件", "asp"),
    ("AutoIt", "au3"),
    ("AviSynth 脚本文件", "avs avsi"),
    ("BaanC 文件", "bc cln"),
    ("Unix 脚本文件", "sh bash bsh csh zsh ksh bash_profile bashrc profile"),
    ("批处理文件", "bat cmd nt"),
    ("BlitzBasic 文件", "bb"),
    ("C 源文件", "c lex"),
    ("CAML 语言文件", "ml mli sml thy"),
    ("CMake 文件", "cmake"),
    ("COBOL 语言文件", "cbl cbd cdb cdc cob"),
    ("Csound 文件", "orc sco csd"),
    ("CoffeeScript 文件", "coffee litcoffee"),
    ("CSV（逗号分隔值）文件", "csv"),
    ("C++ 源文件", "cpp h hpp hxx cxx cc ino"),
    ("C# 源文件", "cs"),
    ("CSS 样式表文件", "css"),
    ("D 语言文件", "d"),
    ("差异文件", "diff patch"),
    ("Erlang 文件", "erl hrl"),
    ("ESCRIPT 文件", "src em"),
    ("Forth 文件", "forth"),
    ("Fortran 自由格式源文件", "f90 f for f95 f2k f23"),
    ("Fortran 固定格式源文件", "f77"),
    ("FreeBasic 文件", "bas bi"),
    ("Gui4Cli 文件", "gui"),
    ("Haskell", "hs lhs las"),
    ("HTML（超文本标记语言）文件", "html htm shtml shtm xhtml xht hta"),
    ("MS INI 配置文件", "ini inf url wer"),
    ("Inno Setup 脚本", "iss"),
    ("Intel HEX 二进制数据", "hex"),
    ("Java 源文件", "java"),
    ("JavaScript 文件", "js jsm jsx ts tsx"),
    ("JSON 文件", "json"),
    ("JSP 脚本文件", "jsp"),
    ("KiXtart 文件", "kix"),
    ("Kotlin 文件", "kt kts"),
    ("Lisp 语言文件", "lsp lisp"),
    ("LaTeX 文件", "tex sty"),
    ("Lua 源文件", "lua"),
    ("Makefile", "mak mk"),
    ("MATLAB 数据文件", "m"),
    ("MMIXAL 文件", "mms"),
    ("扩展 crontab 文件", "tab spf"),
    ("MSDOS 风格/ASCII 艺术", "nfo"),
    ("NSIS 安装脚本文件", "nsi nsh"),
    ("OScript 源文件", "osx"),
    ("Objective-C 源文件", "mm"),
    ("Pascal 源文件", "pas pp p inc lpr"),
    ("Perl 源文件", "pl pm plx"),
    ("PHP 文件", "php php3 php4 php5 phps phpt phtml"),
    ("PostScript 文件", "ps"),
    ("Windows PowerShell", "ps1 psm1"),
    ("属性文件", "properties"),
    ("PureBasic 文件", "pb"),
    ("Python 文件", "py pyw"),
    ("R 语言文件", "r s splus"),
    ("REBOL 文件", "reb r"),
    ("注册表文件", "reg"),
    ("Windows 资源文件", "rc"),
    ("Ruby 文件", "rb rbw"),
    ("Rust 文件", "rs"),
    ("Scheme 文件", "scm smd ss"),
    ("Smalltalk 文件", "st"),
    ("Spice 文件", "scp out"),
    ("SQL（结构化查询语言）文件", "sql"),
    ("Motorola S-Record 二进制数据", "mot srec"),
    ("Swift 文件", "swift"),
    ("Tcl 脚本文件", "tcl"),
    ("Tektronix 扩展 HEX 二进制数据", "tek"),
    ("TeX 文件", "tex"),
    ("Visual Basic 文件", "vb vbs"),
    ("txt2tags 文件", "t2t"),
    ("Verilog 文件", "v sv vh svh"),
    ("VHDL 硬件描述语言文件", "vhd vhdl"),
    ("Visual Prolog 文件", "pro cl i pack ph"),
    ("XML（可扩展标记语言）文件", "xml xaml xsl xslt xsd xul kml svg mxml xsml wsdl xlf xliff"),
    ("YAML 文件", "yml yaml"),
    ("ErrorList", "err"),
    ("Go 源文件", "go"),
    ("Hollywood 脚本", "hws"),
    ("JSON5 文件", "json5 jsonc"),
    ("Microsoft Transact-SQL（SQL Server）文件", "tsql"),
    ("Nim 文件", "nim"),
    ("GDScript 文件", "gd"),
    ("Raku 源文件", "raku rakumod rakudoc rakutest p6 pm6 pod6"),
    ("SAS 文件", "sas"),
    ("TOML 配置文件", "toml"),
    ("TypeScript 文件", "ts tsx"),
    ("Markdown", "md markdown"),
];
/// The list in the form that Windows takes, with "All types" first.
pub fn filter() -> String {
    let mut all = String::from("所有类型 (*.*)\0*.*\0");
    for (name, files) in KINDS {
        let files = format!("*.{}", files.replace(' ', ";*."));
        all += &format!("{name} ({files})\0{files}\0");
    }
    all
}
/// The place in that list, counted from 1, for a file with this name. Without a name
/// it follows the language.
pub fn place(name: &str, lang: &lang::Lang) -> u32 {
    let ext = match name.rsplit_once('.') {
        Some((_, ext)) => ext.to_lowercase(),
        None if name.is_empty() => lang.ext().into(),
        None => return 1,
    };
    let has = |k: &&str| k.split(' ').any(|e| e == ext);
    // Where it comes first says more, so a .ts file is TypeScript and not JavaScript.
    let first = |k: &&str| k.split(' ').next() == Some(&ext);
    let files = || KINDS.iter().map(|k| k.1);
    let at = files().position(|k| first(&k));
    at.or_else(|| files().position(|k| has(&k)))
        .map_or(1, |i| i as u32 + 2)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn starts_with_the_type_of_the_file() {
        let name = |file: &str, lang: &str| {
            let list = filter();
            let i = place(file, lang::named(lang).unwrap()) as usize;
            let name = list.split('\0').nth((i - 1) * 2).unwrap();
            name.split(" (*").next().unwrap().to_owned()
        };
        for (file, lang, want) in [
            ("", "纯文本", "普通文本文件"),
            ("", "Rust", "Rust 文件"),
            ("", "Shell", "Unix 脚本文件"),
            ("", "HTML", "HTML（超文本标记语言）文件"),
            ("a.b.PY", "纯文本", "Python 文件"),
            ("a.ts", "TypeScript", "TypeScript 文件"),
            ("a.hpp", "C++", "C++ 源文件"),
            ("Makefile", "Makefile", "所有类型"),
            ("a.zzz", "纯文本", "所有类型"),
        ] {
            assert_eq!(name(file, lang), want, "{file} {lang}");
        }
        // Every language of SwiftPad has a type.
        for l in lang::all() {
            assert_ne!(place("", l), 1, "{}", l.name);
        }
    }
}
