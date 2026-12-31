use super::{Align,Spacing,Style,Script,W,bool_val,lists::{self,Band,ListDef,Tab}};
use roxmltree::Node;
use std::collections::{HashMap,HashSet};

/// Original, bounded resolver for the subset of WordprocessingML properties
/// understood by the editor. It resolves appearance, not named-style round trips.
/// The rest of what a paragraph and its styles say.
#[derive(Default)]pub(super) struct Extra{pub list:Option<(std::sync::Arc<ListDef>,u8)>,pub tabs:Vec<Tab>,pub band:Band,pub keep:u8,pub page:bool,pub kin:u32}
#[derive(Default)]
pub(super) struct Catalog<'a,'input>{
    pub(super) numbers:HashMap<String,std::sync::Arc<ListDef>>,
    entries:HashMap<String,Node<'a,'input>>,
    defaults:Option<Node<'a,'input>>,
    default_paragraph:Option<String>,
    default_character:Option<String>,
}
fn child<'a,'i>(n:Node<'a,'i>,name:&str)->Option<Node<'a,'i>>{n.children().find(|c|c.has_tag_name((W,name)))}
fn val<'a,'i>(n:Node<'a,'i>,name:&str)->Option<&'a str>{child(n,name)?.attribute((W,"val"))}

pub(super) fn apply_run(style:&mut Style,pr:Option<Node>,toggle:bool){
    let Some(pr)=pr else{return;};
    for c in pr.children().filter(|n|n.is_element()&&n.tag_name().namespace()==Some(W)){
        match c.tag_name().name(){
            "b"=>{let on=bool_val(c);if toggle{if on{style.bold=!style.bold;}}else{style.bold=on;}},
            "i"=>{let on=bool_val(c);if toggle{if on{style.italic=!style.italic;}}else{style.italic=on;}},
            "vertAlign"=>style.script=match c.attribute((W,"val")){Some("superscript")=>Script::Super,Some("subscript")=>Script::Sub,_=>Script::Normal},
            "shd"=>style.background=c.attribute((W,"fill")).and_then(|v|u32::from_str_radix(v,16).ok()).map(|v|v&0xffffff),
            "highlight"=>style.background=match c.attribute((W,"val")){Some("yellow")=>Some(0xffff00),Some("green")=>Some(0x00ff00),Some("cyan")=>Some(0x00ffff),Some("magenta")=>Some(0xff00ff),Some("blue")=>Some(0x0000ff),Some("red")=>Some(0xff0000),Some("black")=>Some(0),Some("white")=>Some(0xffffff),Some("darkBlue")=>Some(0x000080),Some("darkCyan")=>Some(0x008080),Some("darkGreen")=>Some(0x008000),Some("darkMagenta")=>Some(0x800080),Some("darkRed")=>Some(0x800000),Some("darkYellow")=>Some(0x808000),Some("darkGray")=>Some(0x808080),Some("lightGray")=>Some(0xc0c0c0),_=>None},
            "strike"=>style.strike=bool_val(c),
            "u"=>style.underline=c.attribute((W,"val"))!=Some("none")&&bool_val(c),
            "sz"=>if let Some(s)=c.attribute((W,"val")).and_then(|s|s.parse::<u16>().ok()){style.size=s.clamp(12,192);},
            // Keep authored complex-script size separate from the normal size and font fallback.
            "szCs"=>if let Some(s)=c.attribute((W,"val")).and_then(|s|s.parse::<u16>().ok()).filter(|s|(2..=3276).contains(s)){style.script_fonts.cs_size=Some(s);},
            "rFonts"=>{let name=|k|c.attribute((W,k)).map(|v|v.chars().take(31).collect::<String>()).filter(|v|!v.is_empty());if let Some(f)=name("ascii"){style.font=f;}else if let Some(f)=name("hAnsi"){style.font=f;}if let Some(f)=name("hAnsi"){style.script_fonts.hansi=if f==style.font{None}else{Some(f)};}if let Some(f)=name("eastAsia"){style.script_fonts.east_asia=Some(f);}if let Some(f)=name("cs"){style.script_fonts.cs=Some(f);}},
            "color"=>if let Some(col)=c.attribute((W,"val")).and_then(|s|u32::from_str_radix(s,16).ok()){style.color=col&0xffffff;},
            _=>{}
        }
    }
}
pub(super) fn apply_para(align:&mut Align,spacing:&mut Spacing,pr:Option<Node>){
    let Some(pr)=pr else{return;};
    if let Some(j)=child(pr,"jc"){if let Some(v)=j.attribute((W,"val")){*align=match v{"center"=>Align::Center,"right"|"end"=>Align::Right,"both"=>Align::Justify,_=>Align::Left};}}
    if let Some(ind)=child(pr,"ind"){
        let number=|key|ind.attribute((W,key)).and_then(|v|v.parse::<i32>().ok());
        if let Some(n)=number("left").or_else(||number("start")){spacing.left=n.clamp(0,14400);}
        if let Some(n)=number("right").or_else(||number("end")){spacing.right=n.clamp(0,5760);}
        if let Some(n)=number("hanging"){spacing.first=-n.clamp(0,5760);}else if let Some(n)=number("firstLine"){spacing.first=n.clamp(-5760,5760);}
    }
    if let Some(sp)=child(pr,"spacing"){
        let number=|key|sp.attribute((W,key)).and_then(|v|v.parse::<i32>().ok());
        if let Some(n)=number("before"){spacing.before=n.clamp(0,2880);}
        if let Some(n)=number("after"){spacing.after=n.clamp(0,2880);}
        if let Some(n)=number("line"){spacing.line=if matches!(sp.attribute((W,"lineRule")),None|Some("auto")){n.clamp(120,720)}else{240};}
    }
}
impl<'a,'i> Catalog<'a,'i>{
    pub(super) fn new(doc:Option<&'a roxmltree::Document<'i>>)->Self{
        let mut out=Self::default();
        let Some(root)=doc.map(|d|d.root_element()).filter(|n|n.has_tag_name((W,"styles"))) else{return out;};
        out.defaults=child(root,"docDefaults");
        for node in root.children().filter(|n|n.has_tag_name((W,"style"))).take(4096){
            let Some(id)=node.attribute((W,"styleId")).filter(|v|!v.is_empty()&&v.len()<=256) else{continue;};
            let kind=node.attribute((W,"type")).unwrap_or("");
            if !matches!(kind,"paragraph"|"character"){continue;}
            if matches!(node.attribute((W,"default")),Some("1"|"true"|"on")){
                let slot=if kind=="paragraph"{&mut out.default_paragraph}else{&mut out.default_character};
                if slot.is_none(){*slot=Some(id.to_owned());}
            }
            out.entries.entry(id.to_owned()).or_insert(node);
        }
        out
    }
    // A malformed parent loop or overly long chain is ignored rather than
    // recursing indefinitely. Missing parents terminate a valid partial chain.
    fn chain(&self,id:Option<&str>,kind:&str)->Vec<Node<'a,'i>>{
        let mut chain=Vec::new();let mut seen=HashSet::new();
        let mut current=id.and_then(|s|self.entries.get(s).copied());
        while let Some(node)=current{
            if node.attribute((W,"type"))!=Some(kind){break;}
            let Some(id)=node.attribute((W,"styleId")) else{break;};
            if !seen.insert(id)||chain.len()>=64{return Vec::new();}
            chain.push(node);
            current=val(node,"basedOn").and_then(|s|self.entries.get(s).copied());
        }
        chain.reverse();chain
    }
    /// Map built-in heading names or explicit outline level to semantic heading.
    pub(super) fn heading(&self,pr:Option<Node<'a,'i>>)->u8{
        let level=|n:Node|val(n,"outlineLvl").and_then(|s|s.parse::<u8>().ok()).map(|v|if v<=8{v+1}else{0});
        if let Some(d)=pr.and_then(level){return d;}
        let requested=pr.and_then(|n|val(n,"pStyle"));
        let builtin=|name:&str|{let norm=name.to_ascii_lowercase().replace(' ',"");norm.strip_prefix("heading").and_then(|n|n.parse::<u8>().ok()).filter(|n|(1..=9).contains(n))};
        for node in self.chain(requested,"paragraph").into_iter().rev(){
            if let Some(d)=child(node,"pPr").and_then(level){return d;}
            if let Some(h)=val(node,"name").and_then(builtin){return h;}
        }
        requested.and_then(builtin).unwrap_or(0)
    }
    pub(super) fn paragraph(&self,pr:Option<Node<'a,'i>>)->(Align,Spacing,Style,Extra){
        let mut align=Align::default();let mut spacing=Spacing::default();let mut run=Style::default();let mut extra=Extra::default();let mut number:(Option<&str>,u8)=(None,0);let mut close=false;
        // A list brings its own indent, which the same or a later level of formatting can change.
        let mut more=|spacing:&mut Spacing,pr:Option<Node<'a,'i>>|{let Some(pr)=pr else{return};
            if let Some(n)=child(pr,"numPr"){if let Some(v)=val(n,"ilvl").and_then(|v|v.parse::<u8>().ok()){number.1=v.min(8);}if let Some(v)=val(n,"numId"){number.0=Some(v);}
                extra.list=number.0.and_then(|v|self.numbers.get(v)).map(|d|(d.clone(),number.1)).filter(|(d,i)|d.levels[*i as usize].kind()!=super::ListKind::None);if let Some((d,i))=&extra.list{let l=&d.levels[*i as usize];(spacing.left,spacing.first)=if lists::own(d)&&l.left==720*(*i as i32+1){(0,0)}else{(l.left,l.first)};}}
            lists::look(&mut extra.tabs,&mut extra.band,pr);for (bit,tag) in [(2,"keepLines"),(4,"keepNext")]{if let Some(n)=child(pr,tag){extra.keep=extra.keep&!bit|if bool_val(n){bit}else{0};}}
            if let Some(n)=child(pr,"pageBreakBefore"){extra.page=bool_val(n);}if let Some(n)=child(pr,"contextualSpacing"){close=bool_val(n);}};
        if let Some(d)=self.defaults{
            let q=child(d,"pPrDefault").and_then(|n|child(n,"pPr"));more(&mut spacing,q);apply_para(&mut align,&mut spacing,q);
            apply_run(&mut run,child(d,"rPrDefault").and_then(|n|child(n,"rPr")),false);
        }
        let requested=pr.and_then(|n|val(n,"pStyle"));
        let id=requested.filter(|id|self.entries.get(*id).is_some_and(|n|n.attribute((W,"type"))==Some("paragraph"))).or(self.default_paragraph.as_deref());
        for node in self.chain(id,"paragraph"){
            let q=child(node,"pPr");more(&mut spacing,q);apply_para(&mut align,&mut spacing,q);
            apply_run(&mut run,child(node,"rPr"),true);
        }
        more(&mut spacing,pr);apply_para(&mut align,&mut spacing,pr);
        if close{use std::hash::{Hash,Hasher};let mut h=std::hash::DefaultHasher::new();id.hash(&mut h);extra.kin=h.finish() as u32|1;}
        // w:pPr/w:rPr formats the paragraph mark rather than all its runs.
        (align,spacing,run,extra)
    }
    pub(super) fn run(&self,base:&Style,pr:Option<Node<'a,'i>>)->Style{
        let mut result=base.clone();
        let requested=pr.and_then(|n|val(n,"rStyle"));
        let id=requested.filter(|id|self.entries.get(*id).is_some_and(|n|n.attribute((W,"type"))==Some("character"))).or(self.default_character.as_deref());
        for node in self.chain(id,"character"){apply_run(&mut result,child(node,"rPr"),true);}
        apply_run(&mut result,pr,false);
        result
    }
}


pub(super) fn heading_styles_xml()->String{
    let mut s=format!(r#"<w:styles xmlns:w="{W}"><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>"#);
    for i in 1..=9{s.push_str(&format!(r#"<w:style w:type="paragraph" w:styleId="Heading{i}"><w:name w:val="heading {i}"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:outlineLvl w:val="{}"/></w:pPr></w:style>"#,i-1));}
    s.push_str("</w:styles>");s
}
#[cfg(test)]
mod complex_size_tests {
    use super::*;
    #[test]
    fn inherited_and_direct_complex_sizes_are_independent() {
        let sx = format!(r#"<w:styles xmlns:w="{W}">
        <w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="22"/><w:szCs w:val="26"/></w:rPr></w:rPrDefault></w:docDefaults>
        <w:style w:type="paragraph" w:styleId="Base"><w:rPr><w:szCs w:val="28"/></w:rPr></w:style>
        <w:style w:type="paragraph" w:styleId="Child"><w:basedOn w:val="Base"/><w:rPr><w:sz w:val="24"/></w:rPr></w:style>
        <w:style w:type="character" w:styleId="StrongCs"><w:rPr><w:szCs w:val="34"/></w:rPr></w:style>
        </w:styles>"#);
        let doc = roxmltree::Document::parse(&sx).unwrap();
        let cat = Catalog::new(Some(&doc));
        let px = format!(r#"<w:pPr xmlns:w="{W}"><w:pStyle w:val="Child"/></w:pPr>"#);
        let p = roxmltree::Document::parse(&px).unwrap();
        let (_,_,base,_) = cat.paragraph(Some(p.root_element()));
        assert_eq!((base.size,base.script_fonts.cs_size),(24,Some(28)));
        let rx = format!(r#"<w:rPr xmlns:w="{W}"><w:rStyle w:val="StrongCs"/><w:sz w:val="30"/></w:rPr>"#);
        let r = roxmltree::Document::parse(&rx).unwrap();
        let run = cat.run(&base,Some(r.root_element()));
        assert_eq!((run.size,run.script_fonts.cs_size),(30,Some(34)));
        let rx = format!(r#"<w:rPr xmlns:w="{W}"><w:rStyle w:val="StrongCs"/><w:szCs w:val="40"/></w:rPr>"#);
        let r = roxmltree::Document::parse(&rx).unwrap();
        let run = cat.run(&base,Some(r.root_element()));
        assert_eq!((run.size,run.script_fonts.cs_size),(24,Some(40)));
        let mut document = crate::docx::Document::from_text("English Arabic Tamil");
        document.paragraphs[0].runs[0].style = run;
        let bytes = crate::docx::encode_docx(&document).unwrap();
        let restored = crate::docx::read_docx_reader(std::io::Cursor::new(bytes)).unwrap();
        assert_eq!(restored, document);
    }
}
#[cfg(test)]
#[test]
fn writer_reference_default_complex_size() {
    let Some(path)=std::env::var_os("OFFICE_WRITER_REFERENCE_FIXTURE") else {
        eprintln!("NOT RUN: OFFICE_WRITER_REFERENCE_FIXTURE absent");return;
    };
    let source=crate::docx::read_docx(std::path::Path::new(&path)).expect("reference DOCX read");
    let runs:Vec<_>=source.paragraphs.iter().flat_map(|p|p.runs.iter()).collect();
    assert!(!runs.is_empty());
    assert!(runs.iter().all(|r|r.style.script_fonts.cs_size==Some(22)));
    let bytes=crate::docx::encode_docx(&source).unwrap();
    let restored=crate::docx::read_docx_reader(std::io::Cursor::new(bytes)).unwrap();
    let left:Vec<_>=source.paragraphs.iter().flat_map(|p|p.runs.iter()).map(|r|(&r.text,r.style.script_fonts.cs_size)).collect();
    let right:Vec<_>=restored.paragraphs.iter().flat_map(|p|p.runs.iter()).map(|r|(&r.text,r.style.script_fonts.cs_size)).collect();
    assert_eq!(left,right);
    println!("Writer reference inherited complex size verified across {} runs",runs.len());
}
