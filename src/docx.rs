use std::{fs::{self,File,OpenOptions},io::{self,Read,Write,Cursor},path::Path};
use zip::{ZipArchive,ZipWriter,write::SimpleFileOptions,CompressionMethod};
#[path="styles.rs"] mod styles;
#[path="lists.rs"] pub mod lists;
pub use lists::{Band,Tab,ListDef};
#[path="notes.rs"] mod notes;
#[path="pictures.rs"] pub mod pictures;
pub use pictures::Image;
#[path="page_parts.rs"] pub mod page_parts;
#[path="preserve.rs"] pub mod preserve;
pub use page_parts::{PageParts,Numbering,PartAlign};
const W:&str="http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const MAX_XML:u64=12*1024*1024;
pub const MAX_TEXT:usize=500_000;
#[derive(Clone,Copy,Debug,PartialEq,Eq,Default)]pub enum Script{#[default] Normal,Super,Sub}
#[derive(Clone,Debug,Default,PartialEq,Eq)]
pub struct ScriptFonts{pub hansi:Option<String>,pub east_asia:Option<String>,pub cs:Option<String>,pub cs_size:Option<u16>}
/// What a stretch of text stands for.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum FieldKind{Formula,/// Number of the page, or how many there are.
    Number,Text,Check,Drop,Date}
#[derive(Clone,Debug,PartialEq,Eq)]pub struct Field{pub kind:FieldKind,pub title:String,/// Code of a formula, or the form of a date.
    pub code:String,pub items:Vec<String>,/// Tells fields that touch each other apart.
    pub id:i32,/// The text only says what to enter.
    pub hint:bool}
impl Field{
    /// Markup around the runs of a field that shows `text`.
    pub fn markup(&self,text:&str)->(String,&'static str){
        if matches!(self.kind,FieldKind::Formula|FieldKind::Number){return (format!(r#"<w:fldSimple w:instr=" {} ">"#,esc(self.code.trim())),"</w:fldSimple>");}
        let kind=match self.kind{FieldKind::Check=>format!(r#"<w14:checkbox xmlns:w14="{W14}"><w14:checked w14:val="{}"/><w14:checkedState w14:val="2612" w14:font="MS Gothic"/><w14:uncheckedState w14:val="2610" w14:font="MS Gothic"/></w14:checkbox>"#,text.contains('\u{2612}') as u8),
            FieldKind::Drop=>format!("<w:dropDownList>{}</w:dropDownList>",self.items.iter().map(|i|format!(r#"<w:listItem w:displayText="{0}" w:value="{0}"/>"#,esc(i))).collect::<String>()),
            FieldKind::Date=>format!(r#"<w:date><w:dateFormat w:val="{}"/><w:lid w:val="en-GB"/><w:storeMappedDataAs w:val="dateTime"/><w:calendar w:val="gregorian"/></w:date>"#,if self.code.is_empty(){"d MMMM yyyy".into()}else{esc(&self.code)}),_=>"<w:text/>".into()};
        (format!(r#"<w:sdt><w:sdtPr>{}<w:id w:val="{}"/>{}{kind}</w:sdtPr><w:sdtContent>"#,if self.title.is_empty(){String::new()}else{format!(r#"<w:alias w:val="{}"/>"#,esc(&self.title))},self.id,if self.hint{"<w:showingPlcHdr/>"}else{""}),"</w:sdtContent></w:sdt>")
    }
}
const W14:&str="http://schemas.microsoft.com/office/word/2010/wordml";
/// A content control that can be filled in.
fn control_of(n:roxmltree::Node,id:i32)->Option<Field>{
    let p=n.children().find(|c|c.has_tag_name((W,"sdtPr")))?;let one=|t:&str|p.children().find(|c|c.has_tag_name((W,t)));let val=|n:roxmltree::Node|n.attribute((W,"val")).unwrap_or("").to_owned();
    let list=one("dropDownList").or_else(||one("comboBox"));let kind=if p.children().any(|c|c.has_tag_name((W14,"checkbox"))){FieldKind::Check}else if list.is_some(){FieldKind::Drop}else if one("date").is_some(){FieldKind::Date}else if one("text").is_some(){FieldKind::Text}else{return None};
    let items=list.map(|l|l.children().filter(|c|c.has_tag_name((W,"listItem"))).filter_map(|c|c.attribute((W,"displayText")).or_else(||c.attribute((W,"value")))).filter(|t|!t.is_empty()).take(500).map(str::to_owned).collect()).unwrap_or_default();
    Some(Field{kind,title:one("alias").map(val).unwrap_or_default(),code:one("date").and_then(|d|d.children().find(|c|c.has_tag_name((W,"dateFormat")))).map(val).unwrap_or_default(),items,id:one("id").and_then(|n|n.attribute((W,"val"))).and_then(|v|v.parse().ok()).unwrap_or(id),hint:one("showingPlcHdr").is_some_and(bool_val)})
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Style {pub field:Option<std::sync::Arc<Field>>,pub bold:bool,pub italic:bool,pub underline:bool,pub strike:bool,pub background:Option<u32>,pub script:Script,pub image:Option<Image>,pub link:Option<String>,pub size:u16,pub font:String,pub script_fonts:ScriptFonts,pub color:u32}
impl Default for Style{fn default()->Self{Self{field:None,bold:false,italic:false,underline:false,strike:false,background:None,script:Script::Normal,image:None,link:None,size:24,font:"Calibri".into(),script_fonts:ScriptFonts::default(),color:0}}}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Run{pub text:String,pub style:Style}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Default)]
pub enum Align{#[default] Left,Center,Right,Justify}
#[derive(Clone,Debug,PartialEq,Eq,Default)]
pub struct Paragraph{pub align:Align,pub runs:Vec<Run>,pub spacing:Spacing,pub page_break_before:bool,pub list:ListKind,pub heading:u8,
    /// Flow: 2 keeps lines together, 4 keeps with the next paragraph.
    pub keep:u8,/// The last paragraph of a part with its own paper holds the setup of that part.
    pub section:Option<PageSetup>,/// Level in a list, and that list when it is not of the ordinary kind.
    pub level:u8,pub num:Option<std::sync::Arc<ListDef>>,pub tabs:Vec<Tab>,pub band:Band,/// Paragraphs of one kind stand without space between them.
    pub kin:u32,/// A page of a presentation: what belongs to it besides its objects.
    pub slide:Option<std::sync::Arc<crate::pptx::Slide>>}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Default)]pub enum ListKind{#[default] None,Bullet,Decimal}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Spacing{pub before:i32,pub after:i32,pub line:i32,pub left:i32,pub right:i32,pub first:i32}
impl Default for Spacing{fn default()->Self{Self{before:0,after:0,line:240,left:0,right:0,first:0}}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct PageSetup{pub width:i32,pub height:i32,pub left:i32,pub right:i32,pub top:i32,pub bottom:i32,pub border:bool,
    /// Equal text columns and the space between them.
    pub columns:u8,pub gutter:i32,/// Where this part begins: 0 on a new page, 1 on the same page, 2 on an even page, 3 on an odd page.
    pub start:u8,/// Header of ordinary, first and even pages, then the footers: places in the pool, 0 for none.
    pub heads:[u16;6],/// The first page has its own header and footer.
    pub first:bool,/// From the edge of the paper to the header, and to the footer.
    pub up:i32,pub down:i32,/// First page number, or -1 to go on counting, and how numbers are written.
    pub number:i32,pub form:u8}
impl Default for PageSetup{fn default()->Self{Self{width:11906,height:16838,left:1440,right:1440,top:1440,bottom:1440,border:false,columns:1,gutter:720,start:0,heads:[0;6],first:false,up:360,down:360,number:-1,form:0}}}
impl PageSetup{pub fn valid(self)->bool{(4320..=31680).contains(&self.width)&&(4320..=31680).contains(&self.height)&&[self.left,self.right,self.top,self.bottom].iter().all(|v|(0..=5760).contains(v))&&self.left+self.right+1440<self.width&&self.top+self.bottom+1440<self.height&&(1..=4).contains(&self.columns)&&(self.width-self.left-self.right-(self.columns as i32-1)*self.gutter)/self.columns as i32>=360}}
#[derive(Clone,Debug,PartialEq,Eq,Default)]
pub struct Document{pub paragraphs:Vec<Paragraph>,pub setup:PageSetup,pub tables:Vec<Table>,pub parts:PageParts}
#[derive(Clone,Debug,PartialEq,Eq)]pub struct Table{pub at:usize,pub rows:Vec<Row>}
#[derive(Clone,Debug,PartialEq,Eq)]pub struct Row{/// Shown again on every page that the table reaches.
    pub head:bool,pub cells:Vec<Cell>}
#[derive(Clone,Debug,PartialEq,Eq)]pub struct Cell{pub width:i32,pub look:CellLook,pub paragraphs:Vec<Paragraph>}
/// `edges`: lines above 1, left 2, below 4, right 8. `valign`: top, middle, bottom. `down`: 1 starts a cell merged downwards, 2 continues it.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct CellLook{pub fill:Option<u32>,pub edges:u8,pub valign:u8,pub down:u8}
impl Default for CellLook{fn default()->Self{Self{fill:None,edges:15,valign:0,down:0}}}
const STARTS:[&str;4]=["nextPage","continuous","evenPage","oddPage"];
/// Page setup from the properties of a section.
fn section_of(sect:roxmltree::Node)->PageSetup{
    let one=|t:&str|sect.children().find(|n|n.has_tag_name((W,t)));let int=|n:roxmltree::Node,k:&str|n.attribute((W,k)).and_then(|v|v.parse::<i32>().ok());
    let mut p=PageSetup{start:one("type").and_then(|n|n.attribute((W,"val"))).and_then(|v|STARTS.iter().position(|s|*s==v)).unwrap_or(0) as u8,..PageSetup::default()};let plain=p;
    if let Some(c)=one("cols"){
        // Columns of different widths are laid out as equal ones.
        let own=c.children().filter(|n|n.has_tag_name((W,"col"))).count() as i32;let uneven=c.attribute((W,"equalWidth")).is_some_and(|v|matches!(v,"0"|"false"|"off"));let n=if uneven&&own>0{own}else{int(c,"num").unwrap_or(1)};let gap=int(c,"space").unwrap_or(720);
        if (2..=4).contains(&n){p.columns=n as u8;if (0..=2880).contains(&gap){p.gutter=gap;}}
    }
    if let Some(n)=one("pgSz"){p.width=int(n,"w").unwrap_or(p.width);p.height=int(n,"h").unwrap_or(p.height);}
    if let Some(n)=one("pgMar"){let get=|k|int(n,k).unwrap_or(1440);p.left=get("left");p.right=get("right");p.top=get("top");p.bottom=get("bottom");let near=|k|int(n,k).unwrap_or(720).clamp(0,5760);p.up=near("header");p.down=near("footer");}
    p.heads=preserve::heads::slots(sect);p.first=one("titlePg").is_some_and(bool_val);if let Some(n)=one("pgNumType"){p.number=int(n,"start").filter(|v|(0..=1_000_000).contains(v)).unwrap_or(-1);p.form=n.attribute((W,"fmt")).and_then(|v|preserve::heads::FORMS.iter().position(|f|*f==v)).unwrap_or(0) as u8;}
    if let Some(n)=one("pgBorders"){p.border=n.children().any(|n|n.is_element()&&!matches!(n.attribute((W,"val")),Some("none"|"nil")));}
    if p.valid(){p}else{PageSetup{heads:p.heads,first:p.first,number:p.number,form:p.form,..plain}}
}
fn section_xml(p:PageSetup,parts:&PageParts)->String{format!(r#"<w:sectPr>{}{}<w:pgSz w:w="{}" w:h="{}" w:orient="{}"/><w:pgMar w:top="{}" w:bottom="{}" w:left="{}" w:right="{}" w:header="{}" w:footer="{}" w:gutter="0"/>{}{}{}{}</w:sectPr>"#,page_parts::references(parts),if p.start>0{format!(r#"<w:type w:val="{}"/>"#,STARTS[p.start as usize%4])}else{String::new()},p.width,p.height,if p.width>p.height{"landscape"}else{"portrait"},p.top,p.bottom,p.left,p.right,p.up,p.down,if p.border{r#"<w:pgBorders w:offsetFrom="page"><w:top w:val="single" w:sz="6" w:space="9" w:color="30343A"/><w:left w:val="single" w:sz="6" w:space="9" w:color="30343A"/><w:bottom w:val="single" w:sz="6" w:space="9" w:color="30343A"/><w:right w:val="single" w:sz="6" w:space="9" w:color="30343A"/></w:pgBorders>"#}else{""},if p.number>=0||p.form>0{format!("<w:pgNumType{}{}/>",if p.form>0{format!(r#" w:fmt="{}""#,preserve::heads::FORMS[p.form as usize%5])}else{String::new()},if p.number>=0{format!(r#" w:start="{}""#,p.number)}else{String::new()})}else{String::new()},if p.columns>1{format!(r#"<w:cols w:num="{}" w:space="{}"/>"#,p.columns,p.gutter)}else{String::new()},if p.first{"<w:titlePg/>"}else{""})}
/// Column edges shared by all rows, and how many columns each cell covers.
pub fn table_grid(t:&Table)->(Vec<i32>,Vec<Vec<usize>>){
    let mut e:Vec<i32>=t.rows.iter().flat_map(|r|r.cells.iter().scan(0,|x,c|{*x+=c.width;Some(*x)})).collect();e.sort();e.dedup_by(|b,a|*b-*a<60);
    let spans=t.rows.iter().map(|r|{let (mut x,mut from)=(0,0);r.cells.iter().map(|c|{x+=c.width;let to=e.iter().enumerate().min_by_key(|v|(v.1-x).abs()).map_or(0,|v|v.0)+1;let n=to.saturating_sub(from).max(1);from=to;n}).collect()}).collect();(std::iter::once(0).chain(e.iter().copied()).zip(&e).map(|(a,b)|b-a).collect(),spans)
}
pub fn borders_xml(edges:u8)->String{format!("<w:tcBorders>{}</w:tcBorders>",[("top",1),("left",2),("bottom",4),("right",8)].iter().map(|(n,b)|if edges&b!=0{format!(r#"<w:{n} w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#)}else{format!(r#"<w:{n} w:val="nil"/>"#)}).collect::<String>())}
/// Cell properties after the width, in the order the file format wants.
pub fn look_xml(l:&CellLook,span:usize)->Vec<(&'static str,String)>{
    let mut v=vec![];if span>1{v.push(("gridSpan",format!(r#"<w:gridSpan w:val="{span}"/>"#)));}if l.down>0{v.push(("vMerge",if l.down==1{r#"<w:vMerge w:val="restart"/>"#.into()}else{"<w:vMerge/>".into()}));}
    if l.edges!=15{v.push(("tcBorders",borders_xml(l.edges)));}
    if let Some(c)=l.fill{v.push(("shd",format!(r#"<w:shd w:val="clear" w:color="auto" w:fill="{c:06X}"/>"#)));}if l.valign>0{v.push(("vAlign",format!(r#"<w:vAlign w:val="{}"/>"#,if l.valign==1{"center"}else{"bottom"})));}v
}
impl Table{#[cfg(test)]pub fn blank(at:usize,rows:usize,cols:usize,width:i32)->Self{Self{at,rows:(0..rows).map(|_|Row{head:false,cells:(0..cols).map(|_|Cell{width:(width/cols.max(1) as i32).max(240),look:CellLook::default(),paragraphs:vec![Paragraph::default()]}).collect()}).collect()}}}
impl Document{
    #[cfg(test)]
    pub fn plain(&self)->String{self.paragraphs.iter().map(|p|p.runs.iter().map(|r|r.text.as_str()).collect::<String>()).collect::<Vec<_>>().join("\n")}
    pub fn from_text(text:&str)->Self{let text=text.replace("\r\n","\n").replace('\r',"\n");Self{paragraphs:text.split('\n').map(|s|Paragraph{runs:if s.is_empty(){vec![]}else{vec![Run{text:s.into(),style:Style::default()}]},..Paragraph::default()}).collect(),setup:PageSetup::default(),tables:vec![],parts:PageParts::default()}}
}
pub fn valid_url(s:&str)->bool{let rest=s.strip_prefix("https://").or_else(||s.strip_prefix("http://"));rest.is_some_and(|r|!r.is_empty()&&!r.starts_with('/')&&!r.split(['/', '?', '#']).next().unwrap_or("").contains('@')&&!r.split(['/', '?', '#']).next().unwrap_or("").is_empty())&&s.len()<=1024&&s.bytes().all(|b|b.is_ascii_graphic()&&!matches!(b,b'"'|b'<'|b'>'|b'\\'|b'{'|b'}'|b'|'|96))}
/// Split visible URL tokens into actual link runs without using hidden editor fields.
pub fn mark_urls(p:&mut Paragraph){let mut runs=Vec::new();for r in p.runs.drain(..){if r.style.image.is_some(){runs.push(r);continue;}let mut pos=0;let text=&r.text;for token in text.split_whitespace(){let Some(rel)=text[pos..].find(token)else{break;};let start=pos+rel;let end=start+token.len();if start>pos{runs.push(Run{text:text[pos..start].into(),style:r.style.clone()});}let mut style=r.style.clone();style.link=if valid_url(token){Some(token.into())}else{None};runs.push(Run{text:token.into(),style});pos=end;}if pos<text.len(){runs.push(Run{text:text[pos..].into(),style:r.style.clone()});}}
let mut merged:Vec<Run>=Vec::new();for r in runs{if let Some(last)=merged.last_mut(){if last.style==r.style&&last.style.image.is_none(){last.text.push_str(&r.text);continue;}}merged.push(r);}p.runs=merged;}
fn invalid(s:impl ToString)->io::Error{io::Error::new(io::ErrorKind::InvalidData,s.to_string())}
/// A page break inside a paragraph is kept as a form feed.
fn page_br(n:roxmltree::Node)->bool{n.attribute((W,"type"))==Some("page")}
pub fn esc(s:&str)->String {let mut out=String::new();for c in s.chars(){match c{'&'=>out.push_str("&amp;"),'<'=>out.push_str("&lt;"),'>'=>out.push_str("&gt;"),'"'=>out.push_str("&quot;"),'\''=>out.push_str("&apos;"),c if c<' '&&c!='\t'&&c!='\n'&&c!='\r'=>out.push('\u{fffd}'),c=>out.push(c)}}out}
fn bool_val(node:roxmltree::Node)->bool{!matches!(node.attribute((W,"val")),Some("0"|"false"|"off"))}
#[cfg(test)]pub fn parse_xml(xml:&str)->io::Result<Document>{parse_xml_with_styles(xml,None)}
#[cfg(test)]fn parse_xml_with_styles(xml:&str,style_xml:Option<&str>)->io::Result<Document>{parse_xml_parts(xml,style_xml,None,None,None)}
/// A paragraph without its words, and the look they begin with.
fn plain_paragraph<'a,'i>(catalog:&styles::Catalog<'a,'i>,pr:Option<roxmltree::Node<'a,'i>>)->(Paragraph,Style){
    let (align,spacing,base,extra)=catalog.paragraph(pr);let (num,level)=extra.list.map_or((None,0),|v|(Some(v.0),v.1));
    (Paragraph{align,spacing,page_break_before:extra.page,list:num.as_ref().map_or(ListKind::None,|d|d.levels[level as usize].kind()),level,num:num.filter(|d|!lists::own(d)),tabs:extra.tabs,band:extra.band,kin:extra.kin,heading:catalog.heading(pr),keep:extra.keep,..Paragraph::default()},base)
}
fn parse_xml_parts(xml:&str,style_xml:Option<&str>,numbering_xml:Option<&str>,images:Option<&std::collections::HashMap<String,Vec<u8>>>,links:Option<&std::collections::HashMap<String,String>>)->io::Result<Document>{
    let doc=roxmltree::Document::parse(xml).map_err(invalid)?;
    let style_doc=style_xml.map(roxmltree::Document::parse).transpose().map_err(invalid)?;let mut catalog=styles::Catalog::new(style_doc.as_ref());
    let number_doc=numbering_xml.map(roxmltree::Document::parse).transpose().map_err(invalid)?;if let Some(n)=&number_doc{catalog.numbers=lists::read(n.root_element());}
    let root=doc.root_element();if root.tag_name().namespace()!=Some(W)||root.tag_name().name()!="document"{return Err(invalid("Not a WordprocessingML document"));}
    let body=root.children().find(|n|n.has_tag_name((W,"body"))).ok_or_else(||invalid("Missing document body"))?;
    if body.descendants().any(|n|(n.has_tag_name((W,"pict"))||n.has_tag_name((W,"object")))&&!n.ancestors().any(|a|a.tag_name().name()=="Fallback"||a.tag_name().name()=="drawing")){return Err(invalid("Legacy drawings and embedded objects are not supported."));}let mut paragraphs=Vec::new();let mut tables=Vec::new();let mut units=0usize;let mut image_count=0usize;let mut image_bytes=0usize;
    let mut fields=0i32;let mut controls=std::collections::HashMap::new();
    let mut parse_paragraph=|para:roxmltree::Node|->io::Result<Paragraph>{
        let mut codes:Vec<(String,Option<std::sync::Arc<Field>>)>=vec![];
        let pr=para.children().find(|n|n.has_tag_name((W,"pPr")));
        let (mut p,base_style)=plain_paragraph(&catalog,pr);
        for n in para.descendants().filter(|n|n.has_tag_name((W,"r"))&&n.ancestors().find(|p|p.has_tag_name((W,"p")))==Some(para)){
            let mut style=catalog.run(&base_style,n.children().find(|n|n.has_tag_name((W,"rPr"))));if let Some(h)=n.ancestors().find(|n|n.has_tag_name((W,"hyperlink"))){let id=h.attribute(("http://schemas.openxmlformats.org/officeDocument/2006/relationships","id")).ok_or_else(||invalid("Unsupported internal hyperlink"))?;style.link=Some(links.and_then(|m|m.get(id)).ok_or_else(||invalid("Unsupported hyperlink target; use HTTP(S) links"))?.clone());}
            let formula=|code:&str,fields:&mut i32|{*fields+=1;let word=code.split_whitespace().next().unwrap_or("").to_ascii_uppercase();let kind=if word.starts_with('='){Some(FieldKind::Formula)}else if matches!(word.as_str(),"PAGE"|"NUMPAGES"|"SECTIONPAGES"|"SECTION"){Some(FieldKind::Number)}else{None};kind.map(|kind|std::sync::Arc::new(Field{kind,title:String::new(),code:code.trim().into(),items:vec![],id:-1_000_000_000-*fields,hint:false}))};
            style.field=n.ancestors().skip(1).take_while(|a|*a!=para).filter(|a|a.has_tag_name((W,"sdt"))||a.has_tag_name((W,"fldSimple"))).find_map(|a|controls.entry(a.id()).or_insert_with(||{fields+=1;if a.has_tag_name((W,"sdt")){control_of(a,-1_000_000_000-fields).map(std::sync::Arc::new)}else{a.attribute((W,"instr")).and_then(|i|formula(i,&mut fields))}}).clone()).or_else(||codes.iter().rev().find_map(|c|c.1.clone()));
            let mut text=String::new();
            // Text and pictures keep their order within the run.
            for c in n.children().filter(|n|n.is_element()){let object=c.has_tag_name((W,"drawing"))||c.tag_name().name()=="AlternateContent"||crate::equation::is_math(c);if !object&&c.tag_name().namespace()!=Some(W){continue;}match c.tag_name().name(){"instrText"=>if let Some(v)=codes.last_mut()&&v.1.is_none(){v.0.push_str(c.text().unwrap_or(""));},"fldChar"=>{units+=text.encode_utf16().count();if !text.is_empty(){p.runs.push(Run{text:std::mem::take(&mut text),style:style.clone()});}match c.attribute((W,"fldCharType")){Some("begin")=>codes.push((String::new(),None)),Some("separate")=>if let Some(v)=codes.last_mut(){v.1=formula(&v.0,&mut fields);if v.1.is_some(){style.field=v.1.clone();}},_=>if codes.pop().is_some_and(|v|v.1.is_some()){style.field=codes.iter().rev().find_map(|c|c.1.clone());}}},"t"=>text.push_str(c.text().unwrap_or("")),"tab"=>text.push('\t'),"br"|"cr"=>text.push(if page_br(c){'\u{c}'}else{'\n'}),_ if object=>{
                units+=text.encode_utf16().count();if !text.is_empty(){p.runs.push(Run{text:std::mem::take(&mut text),style:style.clone()});}
                let image=pictures::from_drawing(c,images)?;image_count+=1;image_bytes+=image.png.len();if image_count>pictures::MAX_COUNT||image_bytes>pictures::MAX_TOTAL{return Err(invalid("This document has too many or too large pictures."));}let mut st=style.clone();st.image=Some(image);p.runs.push(Run{text:"\u{fffc}".into(),style:st});},_=>{}}}
            units+=text.encode_utf16().count();if units>MAX_TEXT{return Err(invalid("Document exceeds the prototype text limit"));}
            if !text.is_empty(){p.runs.push(Run{text,style});}
        }
        Ok(p)
    };
    let mut cell_count=0usize;
    for node in body.descendants().filter(|n|(n.has_tag_name((W,"p"))||n.has_tag_name((W,"tbl")))&&!inside_drawing(*n)){
        if node.ancestors().skip(1).any(|a|a.has_tag_name((W,"tbl"))){continue;}
        if node.has_tag_name((W,"p")){let mut p=parse_paragraph(node)?;p.section=node.children().find(|n|n.has_tag_name((W,"pPr"))).and_then(|n|n.children().find(|n|n.has_tag_name((W,"sectPr")))).map(section_of);paragraphs.push(p);if paragraphs.len()>MAX_TEXT{return Err(invalid("Too many paragraphs"));}continue;}
        if node.descendants().skip(1).any(|n|n.has_tag_name((W,"tbl"))&&!inside_drawing(n)||n.has_tag_name((W,"hMerge"))){return Err(invalid("Nested or old-style merged tables are not supported yet; open the original in another editor."));}
        let grid:Vec<i32>=node.children().find(|n|n.has_tag_name((W,"tblGrid"))).into_iter().flat_map(|n|n.children()).filter(|n|n.has_tag_name((W,"gridCol"))).map(|n|n.attribute((W,"w")).and_then(|v|v.parse().ok()).unwrap_or(1800).clamp(240,24000)).collect();
        let mut rows=Vec::new();let named=|n:roxmltree::Node,t:&str|n.children().any(|c|c.has_tag_name((W,t)));let line=|n:Option<roxmltree::Node>,t:&str|n.and_then(|n|n.children().find(|c|c.has_tag_name((W,t)))).map(|c|!matches!(c.attribute((W,"val")),None|Some("nil"|"none")));
        // Lines from a table style are assumed; without a style and lines there are none.
        let props=node.children().find(|n|n.has_tag_name((W,"tblPr")));let lines=props.and_then(|n|n.children().find(|n|n.has_tag_name((W,"tblBorders"))));let styled=props.is_some_and(|n|named(n,"tblStyle"));let count=node.children().filter(|n|n.has_tag_name((W,"tr"))).count();
        for r in node.children().filter(|n|n.has_tag_name((W,"tr"))){
            let mut cells=Vec::new();let mut col=0;let number=rows.len();let width_of=r.children().filter(|n|n.has_tag_name((W,"tc"))).count();
            for c in r.children().filter(|n|n.has_tag_name((W,"tc"))){
                let tc=c.children().find(|n|n.has_tag_name((W,"tcPr")));let one=|t:&str|tc.and_then(|n|n.children().find(|n|n.has_tag_name((W,t))));let span=one("gridSpan").and_then(|n|n.attribute((W,"val"))).and_then(|v|v.parse::<usize>().ok()).unwrap_or(1).clamp(1,63);let across:i32=grid.get(col..col+span).map_or(0,|v|v.iter().sum());col+=span;
                let own=one("tcBorders");let edge=|bit:u8,t:&[&str],outer:&str,inner:&str,at_edge:bool|if t.iter().find_map(|t|line(own,t)).or_else(||line(lines,if at_edge{outer}else{inner})).unwrap_or(styled&&lines.is_none()){bit}else{0};let last=cells.len()+1==width_of;
                let look=CellLook{fill:one("shd").and_then(|n|n.attribute((W,"fill"))).and_then(|v|u32::from_str_radix(v,16).ok()).filter(|v|*v<=0xffffff),edges:edge(1,&["top"],"top","insideH",number==0)|edge(2,&["left","start"],if line(lines,"start").is_some(){"start"}else{"left"},"insideV",cells.is_empty())|edge(4,&["bottom"],"bottom","insideH",number+1==count)|edge(8,&["right","end"],if line(lines,"end").is_some(){"end"}else{"right"},"insideV",last),valign:match one("vAlign").and_then(|n|n.attribute((W,"val"))){Some("center")=>1,Some("bottom")=>2,_=>0},down:one("vMerge").map_or(0,|n|if n.attribute((W,"val"))==Some("restart"){1}else{2})};
                let width=tc.and_then(|n|n.children().find(|n|n.has_tag_name((W,"tcW")))).filter(|n|matches!(n.attribute((W,"type")),None|Some("dxa"))).and_then(|n|n.attribute((W,"w"))).and_then(|v|v.parse::<i32>().ok()).filter(|v|*v>0).filter(|v|span==1||(v-across).abs()<=across/20).unwrap_or(if across>0{across}else{1800}).clamp(240,24000);
                let mut ps=Vec::new();for para in c.descendants().filter(|n|n.has_tag_name((W,"p"))&&!inside_drawing(*n)){ps.push(parse_paragraph(para)?);}
                if ps.is_empty(){ps.push(Paragraph::default());}cells.push(Cell{width,look,paragraphs:ps});cell_count+=1;if cells.len()>32||cell_count>4096{return Err(invalid("Table exceeds supported cell limit"));}
            }
            if cells.is_empty(){return Err(invalid("Empty table row"));}rows.push(Row{head:r.children().find(|n|n.has_tag_name((W,"trPr"))).and_then(|n|n.children().find(|n|n.has_tag_name((W,"tblHeader")))).is_some_and(bool_val),cells});if rows.len()>200{return Err(invalid("Table exceeds supported row limit"));}
        }
        if rows.is_empty(){return Err(invalid("Empty table"));}tables.push(Table{at:paragraphs.len(),rows});
    }
    if paragraphs.is_empty()&&tables.is_empty(){paragraphs.push(Paragraph::default());}let setup=body.children().find(|n|n.has_tag_name((W,"sectPr"))).map_or_else(PageSetup::default,section_of);
    Ok(Document{paragraphs,setup,tables,parts:PageParts::default()})
}
pub fn read_docx(path:&Path)->io::Result<Document>{
    let file=File::open(path)?;if file.metadata()?.len()>100*1024*1024{return Err(invalid("DOCX exceeds the 100 MB import limit"));}
    read_docx_reader(file)
}
pub fn read_docx_reader<R:Read+io::Seek>(mut reader:R)->io::Result<Document>{
    let mut all=vec![];reader.read_to_end(&mut all)?;let mut zip=ZipArchive::new(Cursor::new(all.as_slice())).map_err(invalid)?;
    fn bounded_xml<R:Read>(entry:&mut zip::read::ZipFile<'_,R>)->io::Result<String>{
        if entry.size()>MAX_XML{return Err(invalid("Document XML exceeds the import limit"));}
        let mut xml=String::new();entry.by_ref().take(MAX_XML+1).read_to_string(&mut xml)?;
        if xml.len() as u64>MAX_XML{return Err(invalid("Document XML too large"));}Ok(xml)
    }
    let xml=bounded_xml(&mut zip.by_name("word/document.xml").map_err(invalid)?)?;
    let styles=match zip.by_name("word/styles.xml"){
        Ok(mut entry)=>Some(bounded_xml(&mut entry)?),
        Err(zip::result::ZipError::FileNotFound)=>None,
        Err(e)=>return Err(invalid(e))
    };
    let numbering=match zip.by_name("word/numbering.xml"){Ok(mut entry)=>Some(bounded_xml(&mut entry)?),Err(zip::result::ZipError::FileNotFound)=>None,Err(e)=>return Err(invalid(e))};let images=pictures::read_media(&mut zip)?;let mut links=std::collections::HashMap::new();if let Ok(mut e)=zip.by_name("word/_rels/document.xml.rels"){let rels=bounded_xml(&mut e)?;let rel=roxmltree::Document::parse(&rels).map_err(invalid)?;for r in rel.root_element().children().filter(|n|n.is_element()){if r.attribute("Type")==Some("http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink")&&r.attribute("TargetMode")==Some("External"){if let (Some(id),Some(url))=(r.attribute("Id"),r.attribute("Target")){if valid_url(url){links.insert(id.to_owned(),url.to_owned());}}}}}let expanded=notes::import(&xml,|name|{let relxml=bounded_xml(&mut zip.by_name("word/_rels/document.xml.rels").map_err(invalid)?)?;let rel=roxmltree::Document::parse(&relxml).map_err(invalid)?;let typ=format!("http://schemas.openxmlformats.org/officeDocument/2006/relationships/{name}");let target=format!("{name}.xml");let absolute=format!("/word/{name}.xml");if rel.root_element().children().filter(|n|n.is_element()&&n.attribute("Type")==Some(typ.as_str())&&n.attribute("TargetMode")!=Some("External")&&matches!(n.attribute("Target"),Some(t) if t==target||t==absolute)).count()!=1{return Err(invalid("Missing or nonstandard note relationship."));}bounded_xml(&mut zip.by_name(&format!("word/{name}.xml")).map_err(invalid)?)})?;let mut doc=parse_xml_parts(&expanded,styles.as_deref(),numbering.as_deref(),Some(&images),Some(&links))?;if preserve::heads::attach(&mut zip,&xml,&mut doc){return Err(invalid("These headers or footers are not supported."));}Ok(doc)
}
/// Paragraphs of text boxes belong to their drawing.
fn inside_drawing(n:roxmltree::Node)->bool{n.ancestors().skip(1).any(|a|a.has_tag_name((W,"txbxContent"))||a.has_tag_name((W,"drawing")))}
fn font_attrs(f:&ScriptFonts)->String{let mut out=String::new();for (k,v) in [("eastAsia",&f.east_asia),("cs",&f.cs)]{if let Some(v)=v{out.push_str(&format!(" w:{k}=\"{}\"",esc(v)));}}out}
fn paragraph_xml(out:&mut String,p:&Paragraph,images:&mut Vec<Image>,links:&mut Vec<String>,bookmark:Option<usize>,plan:&lists::Plan){
        let align=match p.align{Align::Left=>"left",Align::Center=>"center",Align::Right=>"right",Align::Justify=>"both"};
        out.push_str("<w:p><w:pPr>");if (1..=9).contains(&p.heading){out.push_str(&format!(r#"<w:pStyle w:val="Heading{}"/>"#,p.heading));}if p.keep&4!=0{out.push_str("<w:keepNext/>");}if p.keep&2!=0{out.push_str("<w:keepLines/>");}if p.page_break_before{out.push_str("<w:pageBreakBefore/>");}if p.list!=ListKind::None{out.push_str(&format!(r#"<w:numPr><w:ilvl w:val="{}"/><w:numId w:val="{}"/></w:numPr>"#,p.level,plan.of.get(&(p as *const _ as usize)).map_or(0,|k|k+1)));}out.push_str(&lists::border_xml(&p.band,false));out.push_str(&lists::fill_xml(&p.band,false));out.push_str(&lists::tabs_xml(&p.tabs,&[]));out.push_str(&format!(r#"<w:spacing w:before="{}" w:after="{}" w:line="{}" w:lineRule="auto"/>{}<w:jc w:val="{align}"/>{}</w:pPr>"#,p.spacing.before,p.spacing.after,p.spacing.line,if p.list!=ListKind::None&&p.num.is_none()&&(p.spacing.left,p.spacing.right,p.spacing.first)==(0,0,0){String::new()}else{format!(r#"<w:ind w:left="{}" w:right="{}" {}="{}"/>"#,p.spacing.left,p.spacing.right,if p.spacing.first<0{"w:hanging"}else{"w:firstLine"},p.spacing.first.abs())}+if p.kin!=0{"<w:contextualSpacing/>"}else{""},if (1..=9).contains(&p.heading){format!(r#"<w:outlineLvl w:val="{}"/>"#,p.heading-1)}else{String::new()}));
        if let Some(id)=bookmark{out.push_str(&format!(r#"<w:bookmarkStart w:id="{id}" w:name="OfficeHeading_{id}"/>"#));}
        let mut open:Option<(i32,&str)>=None;
        for r in &p.runs{let s=&r.style;let f=s.field.as_ref();if open.map(|o|o.0)!=f.map(|f|f.id){if let Some(o)=open.take(){out.push_str(o.1);}if let Some(f)=f{let m=f.markup(&r.text);out.push_str(&m.0);open=Some((f.id,m.1));}}if let Some(d)=s.image.as_ref().and_then(preserve::nest::grid).and_then(|g|preserve::nest::doc(g.doc)){let mut t=String::new();blocks_xml(&mut t,&d,images,links,plan,false);out.push_str(&preserve::nest::wrapped(&t));continue;}if let Some(img)=&s.image{images.push(img.clone());out.push_str(&pictures::drawing_xml(img,images.len()));continue;}
            if let Some(url)=&s.link{let id=if let Some(i)=links.iter().position(|u|u==url){i+1}else{links.push(url.clone());links.len()};out.push_str(&format!(r#"<w:hyperlink r:id="rIdLink{id}">"#));}out.push_str(&format!(r#"<w:r><w:rPr><w:rFonts w:ascii="{}" w:hAnsi="{}"{}/><w:b w:val="{}"/><w:i w:val="{}"/><w:strike w:val="{}"/><w:color w:val="{:06X}"/><w:sz w:val="{}"/>{}<w:u w:val="{}"/>"#,esc(&s.font),esc(s.script_fonts.hansi.as_deref().unwrap_or(&s.font)),font_attrs(&s.script_fonts),s.bold as u8,s.italic as u8,s.strike as u8,s.color,s.size,s.script_fonts.cs_size.map(|v|format!(r#"<w:szCs w:val="{v}"/>"#)).unwrap_or_default(),if s.underline{"single"}else{"none"}));if let Some(bg)=s.background{out.push_str(&format!(r#"<w:shd w:val="clear" w:color="auto" w:fill="{:06X}"/>"#,bg&0xffffff));}out.push_str(&format!(r#"<w:vertAlign w:val="{}"/></w:rPr>"#,match s.script{Script::Normal=>"baseline",Script::Super=>"superscript",Script::Sub=>"subscript"}));
            let mut chunk=String::new();
            let flush=|out:&mut String,chunk:&mut String|{if !chunk.is_empty(){out.push_str("<w:t xml:space=\"preserve\">");out.push_str(&esc(chunk));out.push_str("</w:t>");chunk.clear();}};
            for c in r.text.chars(){match c{'\t'=>{flush(out,&mut chunk);out.push_str("<w:tab/>");},'\n'|'\u{000b}'=>{flush(out,&mut chunk);out.push_str("<w:br/>");},'\u{c}'=>{flush(out,&mut chunk);out.push_str(r#"<w:br w:type="page"/>"#);},_=>chunk.push(c)}}flush(out,&mut chunk);out.push_str("</w:r>");if s.link.is_some(){out.push_str("</w:hyperlink>");}
        }
        if let Some(id)=bookmark{out.push_str(&format!(r#"<w:bookmarkEnd w:id="{id}"/>"#));}if let Some(o)=open{out.push_str(o.1);}out.push_str("</w:p>");
}
fn table_xml(out:&mut String,t:&Table,images:&mut Vec<Image>,links:&mut Vec<String>,plan:&lists::Plan){
    out.push_str(r#"<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/><w:tblBorders><w:top w:val="single" w:sz="4"/><w:left w:val="single" w:sz="4"/><w:bottom w:val="single" w:sz="4"/><w:right w:val="single" w:sz="4"/><w:insideH w:val="single" w:sz="4"/><w:insideV w:val="single" w:sz="4"/></w:tblBorders><w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid>"#);
    let (grid,spans)=table_grid(t);for w in grid{out.push_str(&format!(r#"<w:gridCol w:w="{w}"/>"#));}out.push_str("</w:tblGrid>");
    for (row,spans) in t.rows.iter().zip(spans){out.push_str("<w:tr>");if row.head{out.push_str("<w:trPr><w:tblHeader/></w:trPr>");}for (c,span) in row.cells.iter().zip(spans){out.push_str(&format!(r#"<w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/>{}</w:tcPr>"#,c.width,look_xml(&c.look,span).into_iter().map(|v|v.1).collect::<String>()));if c.paragraphs.is_empty(){out.push_str("<w:p/>");}else{for p in &c.paragraphs{paragraph_xml(out,p,images,links,None,plan);}}out.push_str("</w:tc>");}out.push_str("</w:tr>");}out.push_str("</w:tbl>");
}
/// The blocks of a document; those of a table in a cell without marks for headings and without an empty end.
fn blocks_xml(out:&mut String,doc:&Document,images:&mut Vec<Image>,links:&mut Vec<String>,plan:&lists::Plan,main:bool){
    let end=doc.paragraphs.len();let bare=!main&&!doc.tables.is_empty()&&doc.paragraphs.last().is_some_and(|p|p.runs.is_empty());
    for i in 0..=end{for t in doc.tables.iter().filter(|t|t.at==i){table_xml(out,t,images,links,plan);}if bare&&i+1==end{continue;}if let Some(p)=doc.paragraphs.get(i){let from=out.len();paragraph_xml(out,p,images,links,(main&&p.heading>0).then_some(i+1),plan);if let Some(q)=p.section.filter(|_|main)&&let Some(at)=out[from..].find("</w:pPr>"){out.insert_str(from+at,&section_xml(q,&doc.parts));}}}
}
fn document_xml(doc:&Document,images:&mut Vec<Image>,links:&mut Vec<String>,plan:&lists::Plan)->String{
    let mut out=format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="{W}" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><w:body>"#);
    blocks_xml(&mut out,doc,images,links,plan,true);
    out.push_str(&section_xml(doc.setup,&doc.parts));out.push_str("</w:body></w:document>");out
}
/// Export the supported document appearance as a standalone, offline HTML file.
pub fn to_html(doc:&Document)->Vec<u8>{
    use std::fmt::Write as _;
    fn table(out:&mut String,t:&Table){use std::fmt::Write as _;out.push_str("<table>");for row in &t.rows{out.push_str("<tr>");for cell in &row.cells{let _=write!(out,"<td style=\"width:{}pt\">",cell.width as f32/20.0);for p in &cell.paragraphs{paragraph(out,p,None);}out.push_str("</td>");}out.push_str("</tr>");}out.push_str("</table>");}
    fn paragraph(out:&mut String,p:&Paragraph,bookmark:Option<usize>){
        use std::fmt::Write as _;
        let align=match p.align{Align::Left=>"left",Align::Center=>"center",Align::Right=>"right",Align::Justify=>"justify"};
        let tag=if p.runs.iter().any(|r|r.style.image.as_ref().is_some_and(|i|preserve::nest::grid(i).is_some())){"div".into()}else if (1..=6).contains(&p.heading){format!("h{}",p.heading)}else if p.heading>6{"h6".into()}else{"p".into()};let anchor=bookmark.map(|id|format!(" id=\"OfficeHeading_{id}\"")).unwrap_or_default();let _=write!(out,"<{tag}{anchor} style=\"text-align:{align};margin:{}pt 0 {}pt;line-height:{};margin-left:{}pt;margin-right:{}pt;text-indent:{}pt;{}\">",p.spacing.before as f32/20.0,p.spacing.after as f32/20.0,p.spacing.line as f32/240.0,p.spacing.left as f32/20.0,p.spacing.right as f32/20.0,p.spacing.first as f32/20.0,if p.page_break_before{"break-before:page;"}else{""});
        if p.runs.is_empty(){out.push_str("<br>");}
        for r in &p.runs{let s=&r.style;if let Some(d)=s.image.as_ref().and_then(preserve::nest::grid).and_then(|g|preserve::nest::doc(g.doc)){for i in 0..=d.paragraphs.len(){for t in d.tables.iter().filter(|t|t.at==i){table(out,t);}if let Some(p)=d.paragraphs.get(i).filter(|p|!p.runs.is_empty()){paragraph(out,p,None);}}continue;}if let Some(img)=&s.image{out.push_str(&pictures::html_image(img));continue;}if let Some(url)=s.link.as_ref().filter(|u|valid_url(u)){out.push_str(&format!("<a href=\"{}\" rel=\"noopener noreferrer\">",esc(url)));}let decoration=match (s.underline,s.strike){(true,true)=>"underline line-through",(true,false)=>"underline",(false,true)=>"line-through",_=>"none"};
            // Numeric CSS values and fixed family names prevent CSS injection.
            let family=match s.font.as_str(){"Times New Roman"|"Georgia"|"Cambria"|"Garamond"|"Palatino Linotype"=>"serif","Consolas"|"Courier New"=>"monospace",_=>"sans-serif"};
            let _=write!(out,"<span style=\"font-family:{family};font-size:{}pt;font-weight:{};font-style:{};color:#{:06X};text-decoration:{decoration};{};vertical-align:{}\">",s.size as f32/2.0,if s.bold{"bold"}else{"normal"},if s.italic{"italic"}else{"normal"},s.color&0xffffff,s.background.map(|v|format!("background-color:#{:06X}",v&0xffffff)).unwrap_or_default(),match s.script{Script::Normal=>"baseline",Script::Super=>"super",Script::Sub=>"sub"});
            out.push_str(&esc(&r.text.replace('\u{c}',"\u{e00c}")).replace('\u{e00c}',r#"<br style="page-break-after:always">"#).replace('\n',"<br>").replace('\t',"&#9;"));out.push_str("</span>");if s.link.as_ref().is_some_and(|u|valid_url(u)){out.push_str("</a>");}
        }
        out.push_str(&format!("</{tag}>"));
    }
    let mut out=String::from("<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Document</title><style>body{margin:0 auto;padding:2rem;max-width:54rem;line-height:1.4;font-family:sans-serif}p{white-space:pre-wrap;overflow-wrap:anywhere}table{border-collapse:collapse;width:100%;margin:1em 0}td{border:1px solid #888;padding:.35em;vertical-align:top}li>p{margin:0}@media print{body{padding:0}}</style><body>");
    if doc.parts.has_header(){out.push_str(&format!("<header>{}</header>",esc(&doc.parts.header)));}
    let mut list=ListKind::None;
    let close_list=|out:&mut String,list:&mut ListKind|{match *list{ListKind::Bullet=>out.push_str("</ul>"),ListKind::Decimal=>out.push_str("</ol>"),_=>{}}*list=ListKind::None;};
    for i in 0..=doc.paragraphs.len(){
        for t in doc.tables.iter().filter(|t|t.at==i){close_list(&mut out,&mut list);table(&mut out,t);}
        if let Some(p)=doc.paragraphs.get(i){if p.list!=list{close_list(&mut out,&mut list);list=p.list;match list{ListKind::Bullet=>out.push_str("<ul>"),ListKind::Decimal=>out.push_str("<ol>"),_=>{}}}if list!=ListKind::None{out.push_str("<li>");}paragraph(&mut out,p,(p.heading>0).then_some(i+1));if list!=ListKind::None{out.push_str("</li>");}}
    }
    close_list(&mut out,&mut list);if !doc.parts.footer.is_empty(){out.push_str(&format!("<footer>{}</footer>",esc(&doc.parts.footer)));}out.push_str("</body></html>");out.into_bytes()
}
#[cfg(test)]#[test]fn html_escapes_text_and_exports_table(){let mut d=Document::from_text("<script>alert(1)</script>");d.paragraphs[0].runs[0].style.strike=true;d.tables.push(Table::blank(1,2,2,8000));let html=String::from_utf8(to_html(&d)).unwrap();assert!(html.contains("&lt;script&gt;"));assert!(!html.contains("<script>"));assert!(html.contains("line-through"));assert!(html.contains("<table>"));}
pub fn encode_docx(doc:&Document)->io::Result<Vec<u8>>{
    doc.parts.validate()?;let mut zip=ZipWriter::new(Cursor::new(Vec::new()));let opt=SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let types=r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/><Override PartName="/word/numbering.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml"/></Types>"#;
    let rels=r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;
    let plan=lists::plan(doc);let numbering=lists::part(&plan);
    let document_rels=r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering" Target="numbering.xml"/><Relationship Id="rIdStyles" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#;
    let styles=styles::heading_styles_xml();let mut images=Vec::new();let mut links=Vec::new();let xml=preserve::nest::unwrap(document_xml(doc,&mut images,&mut links,&plan))?;let note_parts=notes::export(&xml)?;let xml=&note_parts.xml;if links.len()>1000||links.iter().any(|u|!valid_url(u)){return Err(invalid("Invalid or too many hyperlink targets"));}if images.len()>pictures::MAX_COUNT||images.iter().map(|img|img.png.len()).sum::<usize>()>pictures::MAX_TOTAL{return Err(invalid("This document has too many or too large pictures."));}let images=pictures::files(&images);if images.iter().map(|i|i.1.png.len()).sum::<usize>()>pictures::MAX_TOTAL{return Err(invalid("This document has too many or too large pictures."));}let document_rels=page_parts::relationships(&pictures::add_relationships(document_rels,&images),&doc.parts);let mut link_rels=String::new();for (i,url) in links.iter().enumerate(){link_rels.push_str(&format!(r#"<Relationship Id="rIdLink{}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="{}" TargetMode="External"/>"#,i+1,esc(url)));}let document_rels=document_rels.replace("</Relationships>",&format!("{link_rels}</Relationships>"));let mut chart_types=String::new();for (i,_) in images.iter().filter(|v|!crate::object_xml::needs_media(&v.1)){chart_types+=&format!(r#"<Override PartName="/word/charts/chart{}.xml" ContentType="{}"/>"#,i,crate::object_xml::CHART_TYPE);}if !chart_types.is_empty(){chart_types=format!(r#"<Default Extension="xlsx" ContentType="{}"/>{chart_types}"#,crate::object_xml::BOOK_TYPE);}let types=types.replace("</Types>",&format!("{chart_types}</Types>"));let types=note_parts.types(&page_parts::types(&types,&doc.parts));let document_rels=note_parts.rels(&document_rels);
    for (name,data) in [("[Content_Types].xml",types.as_str()),("_rels/.rels",rels),("word/document.xml",xml.as_str()),("word/numbering.xml",numbering.as_str()),("word/styles.xml",styles.as_str()),("word/_rels/document.xml.rels",document_rels.as_str())]{zip.start_file(name,opt).map_err(invalid)?;zip.write_all(data.as_bytes())?;}
    if doc.parts.has_header(){zip.start_file("word/header1.xml",opt).map_err(invalid)?;zip.write_all(page_parts::xml(&doc.parts,true).as_bytes())?;}if doc.parts.has_footer(){zip.start_file("word/footer1.xml",opt).map_err(invalid)?;zip.write_all(page_parts::xml(&doc.parts,false).as_bytes())?;}
    for (name,data) in &note_parts.parts{zip.start_file(format!("word/{name}.xml"),opt).map_err(invalid)?;zip.write_all(data.as_bytes())?;}
    for (i,img) in &images{if let Some(c)=img.object.as_deref().and_then(|o|o.chart()){for (name,data) in [(format!("word/charts/chart{i}.xml"),crate::object_xml::chart_xml(c).into_bytes()),(format!("word/charts/_rels/chart{i}.xml.rels"),crate::object_xml::chart_rels(&format!("Chart_data{i}.xlsx")).into_bytes()),(format!("word/embeddings/Chart_data{i}.xlsx"),crate::object_xml::workbook(c)?)]{zip.start_file(name,opt).map_err(invalid)?;zip.write_all(&data)?;}continue;}
        zip.start_file(format!("word/media/image{i}.png"),opt).map_err(invalid)?;zip.write_all(&crate::object_xml::media(img)?)?;}
    let bytes=preserve::heads::dress(zip.finish().map_err(invalid)?.into_inner(),None,doc,None,&mut vec![])?;#[cfg(test)]preserve::tests::dump(None,&bytes);Ok(bytes)
}
pub fn atomic_write(path:&Path,bytes:&[u8])->io::Result<()>{
    let parent=path.parent().unwrap_or(Path::new("."));let name=path.file_name().unwrap_or_default().to_string_lossy();
    let mut temp=None;
    for i in 0..100{let p=parent.join(format!(".{name}.rustoffice-{}-{i}.tmp",std::process::id()));match OpenOptions::new().write(true).create_new(true).open(&p){Ok(f)=>{temp=Some((p,f));break},Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>continue,Err(e)=>return Err(e)}}
    let (p,mut file)=temp.ok_or_else(||invalid("Could not create temporary save file"))?;
    let result=(||{file.write_all(bytes)?;file.sync_all()?;drop(file);fs::rename(&p,path)})();
    if result.is_err(){let _=fs::remove_file(&p);}result
}
pub fn face_for_char(st:&Style,ch:char)->&str{
 let n=ch as u32;
 if matches!(n,0x0590..=0x08ff|0x0900..=0x0dff|0xfb1d..=0xfdff|0xfe70..=0xfeff){st.script_fonts.cs.as_deref().unwrap_or(&st.font)}
 else if matches!(n,0x2e80..=0x9fff|0xac00..=0xd7af|0xf900..=0xfaff|0x20000..=0x2ffff){st.script_fonts.east_asia.as_deref().unwrap_or(&st.font)}
 else if n>127{st.script_fonts.hansi.as_deref().unwrap_or(&st.font)}else{&st.font}
}
/// Run text as displayed: a labelled web link shows its address once, after the label.
pub fn displayed(runs:&[Run],i:usize)->String{
 let r=&runs[i];let Some(url)=r.style.link.as_ref().filter(|u|r.style.image.is_none()&&valid_url(u)) else{return r.text.clone()};
 let same=|q:&Run|q.style.image.is_none()&&q.style.link.as_ref()==Some(url);
 let start=runs[..i].iter().rposition(|q|!same(q)).map_or(0,|n|n+1);let end=runs[i..].iter().position(|q|!same(q)).map_or(runs.len(),|n|i+n);
 if i+1==end&&runs[start..end].iter().map(|q|q.text.as_str()).collect::<String>()!=*url{format!("{} {url}",r.text)}else{r.text.clone()}
}
pub fn to_rtf(doc:&Document)->Vec<u8>{
    let mut fonts=vec!["Calibri".to_string()];let mut colors=vec![0u32];
    for p in doc.paragraphs.iter().chain(doc.tables.iter().flat_map(|t|t.rows.iter().flat_map(|r|r.cells.iter().flat_map(|c|c.paragraphs.iter())))){for r in &p.runs{for f in std::iter::once(&r.style.font).chain(r.style.script_fonts.hansi.iter()).chain(r.style.script_fonts.east_asia.iter()).chain(r.style.script_fonts.cs.iter()){if !fonts.contains(f){fonts.push(f.clone());}}if !colors.contains(&r.style.color){colors.push(r.style.color)}if let Some(bg)=r.style.background{if !colors.contains(&bg){colors.push(bg);}}}}
    for k in doc.tables.iter().flat_map(|t|t.rows.iter()).flat_map(|r|r.cells.iter()).filter_map(|c|c.look.fill){if !colors.contains(&k){colors.push(k);}}
    let mut s=String::from("{\\rtf1\\ansi\\deff0\\uc1{\\fonttbl");
    for (i,f) in fonts.iter().enumerate(){let safe=f.replace(['\\','{','}',';'],"");s.push_str(&format!("{{\\f{i} {safe};}}"))}s.push('}');
    s.push_str("{\\colortbl;");for c in &colors{s.push_str(&format!("\\red{}\\green{}\\blue{};",(c>>16)&255,(c>>8)&255,c&255));}s.push('}');
    s.push_str("{\\stylesheet{\\s0 Normal;}");for i in 1..=9{s.push_str(&format!("{{\\s{i}\\outlinelevel{} Heading {i};}}",i-1));}s.push('}');
    let write_para=|s:&mut String,p:&Paragraph,in_table:bool|{s.push_str(match p.align{Align::Left=>"\\pard\\ql ",Align::Center=>"\\pard\\qc ",Align::Right=>"\\pard\\qr ",Align::Justify=>"\\pard\\qj "});
        s.push_str(&format!("\\s{} ",p.heading.min(9)));if in_table{s.push_str("\\intbl ");}if p.keep&2!=0{s.push_str("\\keep ");}if p.keep&4!=0{s.push_str("\\keepn ");}if p.page_break_before{s.push_str("\\pagebb ");}match p.list{ListKind::None=>{},ListKind::Bullet=>s.push_str("{\\*\\pn\\pnlvlblt\\pnf0\\pnindent360{\\pntxtb\\u8226?}}\\fi-360\\li720 "),ListKind::Decimal=>s.push_str("{\\*\\pn\\pnlvlbody\\pndec\\pnstart1\\pnindent360{\\pntxta.}}\\fi-360\\li720 ")}s.push_str(&format!("\\sb{}\\sa{}\\sl{}\\slmult1 ",p.spacing.before,p.spacing.after,p.spacing.line));if p.list==ListKind::None||p.spacing.left!=0||p.spacing.first!=0||p.spacing.right!=0{s.push_str(&format!("\\li{}\\ri{}\\fi{} ",p.spacing.left,p.spacing.right,p.spacing.first));}
        for (ri,r) in p.runs.iter().enumerate(){let st=&r.style;if let Some(img)=&st.image{s.push_str(&pictures::rtf_picture(img));continue;}let f=fonts.iter().position(|x|x==&st.font).unwrap_or(0);let c=colors.iter().position(|x|x==&st.color).unwrap_or(0)+1;
            let bg=st.background.and_then(|v|colors.iter().position(|x|*x==v)).map(|x|x+1).unwrap_or(0);s.push_str(&format!("\\f{f}\\fs{}\\b{}\\i{}\\ul{}\\strike{}\\cf{c}\\highlight{bg}{} ",st.size,st.bold as u8,st.italic as u8,st.underline as u8,st.strike as u8,match st.script{Script::Normal=>"\\nosupersub",Script::Super=>"\\super",Script::Sub=>"\\sub"}));
            let text=displayed(&p.runs,ri);let mut active=f;for ch in text.chars(){let requested=face_for_char(st,ch);let next=fonts.iter().position(|name|name==requested).unwrap_or(f);if next!=active{s.push_str(&format!("\\f{next} "));active=next;}let mut units=[0u16;2];for &v in ch.encode_utf16(&mut units).iter(){match v{9=>s.push_str("\\tab "),10|11=>s.push_str("\\line "),12=>s.push_str("\\page "),92|123|125=>{s.push('\\');s.push(char::from_u32(v as u32).unwrap())},32..=126=>s.push(char::from_u32(v as u32).unwrap()),_=>s.push_str(&format!("\\u{}?",v as i16))}}}

        }};
    for i in 0..=doc.paragraphs.len(){
        for table in doc.tables.iter().filter(|t|t.at==i){for row in &table.rows{
            s.push_str("\\trowd\\trgaph108 ");let mut edge=0;
            for cell in &row.cells{edge+=cell.width;let l=&cell.look;s.push_str(match l.down{1=>"\\clvmgf",2=>"\\clvmrg",_=>""});s.push_str(match l.valign{1=>"\\clvertalc",2=>"\\clvertalb",_=>""});for (n,b) in [('t',1u8),('l',2),('b',4),('r',8)]{if l.edges&b!=0{s.push_str(&format!("\\clbrdr{n}\\brdrs\\brdrw10"));}}if let Some(k)=l.fill.and_then(|v|colors.iter().position(|x|*x==v)){s.push_str(&format!("\\clcbpat{}",k+1));}s.push_str(&format!("\\cellx{edge}"));}
            s.push(' ');for cell in &row.cells{for (j,p) in cell.paragraphs.iter().enumerate(){write_para(&mut s,p,true);if j+1<cell.paragraphs.len(){s.push_str("\\par ");}}s.push_str("\\cell ");}s.push_str("\\row ");
        }}
        if let Some(p)=doc.paragraphs.get(i){write_para(&mut s,p,false);if i+1<doc.paragraphs.len()||doc.tables.iter().any(|t|t.at==i+1)||p.list!=ListKind::None||p.runs.last().is_some_and(|r|r.text.ends_with(['\n','\u{c}']))||i>0&&p.runs.is_empty()&&!doc.tables.iter().any(|t|t.at==i){s.push_str("\\par\n");}}
    }s.push('}');s.into_bytes()
}
#[cfg(test)]mod tests{use super::*;
    #[test]fn docx_roundtrip(){let d=Document{paragraphs:vec![Paragraph{slide:None,section:None,level:0,num:None,tabs:vec![],band:Default::default(),kin:0,align:Align::Center,runs:vec![Run{text:"A & <tag>\t தமிழ் 中文 😀\nNext".into(),style:Style{field:None,bold:true,italic:true,underline:true,strike:true,background:Some(0xffff00),script:Script::Super,image:None,link:None,size:32,color:0x1267cd,font:"Calibri".into(),script_fonts:ScriptFonts::default()}}],spacing:Spacing{before:120,after:240,line:360,left:720,right:360,first:-360},page_break_before:false,list:ListKind::None,heading:0,keep:0},Paragraph::default()],setup:PageSetup{width:15840,height:12240,..PageSetup::default()},tables:vec![],parts:PageParts::default()};let out=encode_docx(&d).unwrap();let mut z=ZipArchive::new(Cursor::new(out)).unwrap();assert!(z.by_name("[Content_Types].xml").is_ok());let mut x=String::new();z.by_name("word/document.xml").unwrap().read_to_string(&mut x).unwrap();assert_eq!(parse_xml(&x).unwrap(),d);if let Some(path)=std::env::var_os("OFFICE_DOCX_FIXTURE"){atomic_write(Path::new(&path),&encode_docx(&d).unwrap()).unwrap();}}
    #[test]fn invalid_xml(){assert!(parse_xml("<foo/>").is_err());assert!(parse_xml("<w:document>").is_err());}
    #[test]fn atomic_replace(){let p=std::env::temp_dir().join(format!("office-docx-{}.txt",std::process::id()));atomic_write(&p,b"first").unwrap();atomic_write(&p,b"second").unwrap();assert_eq!(fs::read(&p).unwrap(),b"second");fs::remove_file(p).unwrap();}
}



#[cfg(test)]mod style_tests{
    use super::*;
    fn document(body:&str)->String{format!(r#"<w:document xmlns:w="{W}" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><w:body>{body}</w:body></w:document>"#)}
    fn style_table(body:&str)->String{format!(r#"<w:styles xmlns:w="{W}">{body}</w:styles>"#)}
    #[test]fn named_styles_and_direct_overrides(){
        let styles=style_table(r#"
          <w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Arial"/><w:sz w:val="22"/></w:rPr></w:rPrDefault></w:docDefaults>
          <w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:pPr><w:spacing w:after="200"/></w:pPr><w:rPr><w:color w:val="225588"/></w:rPr></w:style>
          <w:style w:type="paragraph" w:styleId="Title"><w:basedOn w:val="Normal"/><w:pPr><w:jc w:val="center"/><w:spacing w:before="240"/></w:pPr><w:rPr><w:b/><w:sz w:val="36"/></w:rPr></w:style>
          <w:style w:type="character" w:styleId="Em"><w:rPr><w:i/><w:u w:val="single"/></w:rPr></w:style>
          <w:style w:type="character" w:styleId="Em2"><w:basedOn w:val="Em"/><w:rPr><w:color w:val="991122"/></w:rPr></w:style>"#);
        let xml=document(r#"<w:p><w:pPr><w:pStyle w:val="Title"/><w:spacing w:after="60"/></w:pPr>
          <w:r><w:t>Title</w:t></w:r><w:r><w:rPr><w:rStyle w:val="Em2"/><w:b w:val="0"/></w:rPr><w:t>italic</w:t></w:r></w:p>
          <w:p><w:r><w:t>Default</w:t></w:r></w:p>"#);
        let d=parse_xml_with_styles(&xml,Some(&styles)).unwrap();
        let p=&d.paragraphs[0];assert_eq!(p.align,Align::Center);assert_eq!((p.spacing.before,p.spacing.after),(240,60));
        let a=&p.runs[0].style;assert_eq!((a.font.as_str(),a.size,a.color,a.bold),("Arial",36,0x225588,true));
        let b=&p.runs[1].style;assert!(!b.bold&&b.italic&&b.underline);assert_eq!(b.color,0x991122);
        let p=&d.paragraphs[1];assert_eq!(p.spacing.after,200);assert_eq!(p.runs[0].style.size,22);
        assert_eq!(parse_xml_with_styles(&document_xml(&d,&mut Vec::new(),&mut Vec::new(),&lists::plan(&d)),None).unwrap(),d);
    }
    #[test]fn style_cycles_and_missing_parent_are_bounded(){
        let styles=style_table(r#"<w:style w:type="paragraph" w:styleId="LoopA"><w:basedOn w:val="LoopB"/></w:style>
        <w:style w:type="paragraph" w:styleId="LoopB"><w:basedOn w:val="LoopA"/></w:style>
        <w:style w:type="paragraph" w:styleId="Missing"><w:basedOn w:val="Unavailable"/><w:rPr><w:sz w:val="30"/></w:rPr></w:style>"#);
        let xml=document(r#"<w:p><w:pPr><w:pStyle w:val="LoopA"/></w:pPr><w:r><w:t>Safe</w:t></w:r></w:p>
        <w:p><w:pPr><w:pStyle w:val="Missing"/></w:pPr><w:r><w:t>Partial</w:t></w:r></w:p>"#);
        let d=parse_xml_with_styles(&xml,Some(&styles)).unwrap();
        assert_eq!(d.paragraphs[0].runs[0].style,Style::default());
        assert_eq!(d.paragraphs[1].runs[0].style.size,30);
    }
    #[test]fn style_toggle_and_direct_override(){
        let styles=style_table(r#"<w:style w:type="paragraph" w:styleId="Base"><w:rPr><w:b/></w:rPr></w:style>
          <w:style w:type="paragraph" w:styleId="Derived"><w:basedOn w:val="Base"/><w:rPr><w:b/></w:rPr></w:style>"#);
        let xml=document(r#"<w:p><w:pPr><w:pStyle w:val="Derived"/></w:pPr><w:r><w:t>not bold</w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>bold</w:t></w:r></w:p>"#);
        let d=parse_xml_with_styles(&xml,Some(&styles)).unwrap();assert!(!d.paragraphs[0].runs[0].style.bold);assert!(d.paragraphs[0].runs[1].style.bold);
    }
    #[test]fn optional_upstream_style_fixture(){
        let Some(path)=std::env::var_os("OFFICE_LIBREOFFICE_STYLE_FIXTURE") else{return;};
        let d=read_docx(Path::new(&path)).unwrap();
        assert!(d.paragraphs.len()>=2);
        assert_eq!((d.paragraphs[0].spacing.before,d.paragraphs[0].spacing.after,d.paragraphs[0].spacing.line),(20,60,288));
        assert!(d.paragraphs.iter().any(|p|(p.spacing.before,p.spacing.after,p.spacing.line)==(220,340,288)),"spacing values: {:?}",d.paragraphs.iter().map(|p|p.spacing).collect::<Vec<_>>());
    }
}

#[cfg(test)]mod structured_tests{use super::*;
    #[test]fn rejects_nested_tables(){
        for cell in [r#"<w:tcPr><w:hMerge/></w:tcPr><w:p/>"#,r#"<w:p/><w:tbl><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#]{
            let xml=format!(r#"<w:document xmlns:w="{W}" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><w:body><w:tbl><w:tr><w:tc>{cell}</w:tc></w:tr></w:tbl></w:body></w:document>"#);
            assert!(parse_xml(&xml).is_err());
        }
    }
}#[cfg(test)]
#[test]fn heading_bookmarks_and_visible_links(){
 let mut d=Document::from_text("Overview\nhttps://example.com/?a=1&b=2\nDetails");d.paragraphs[0].heading=1;d.paragraphs[2].heading=2;mark_urls(&mut d.paragraphs[1]);
 let b=encode_docx(&d).unwrap();let mut z=ZipArchive::new(Cursor::new(b)).unwrap();let mut x=String::new();z.by_name("word/document.xml").unwrap().read_to_string(&mut x).unwrap();
 assert!(x.contains("w:name=\"OfficeHeading_1\""));assert!(x.contains("w:name=\"OfficeHeading_3\""));assert_eq!(x.matches("<w:bookmarkStart ").count(),2);assert_eq!(x.matches("<w:bookmarkEnd ").count(),2);assert!(x.contains("<w:hyperlink r:id=\"rIdLink1\">"));
 let mut rel=String::new();z.by_name("word/_rels/document.xml.rels").unwrap().read_to_string(&mut rel).unwrap();assert!(rel.contains("https://example.com/?a=1&amp;b=2"));assert!(rel.contains("TargetMode=\"External\""));
 let html=String::from_utf8(to_html(&d)).unwrap();assert!(html.contains("id=\"OfficeHeading_1\""));assert!(html.contains("id=\"OfficeHeading_3\""));assert!(html.contains("href=\"https://example.com/?a=1&amp;b=2\""));
 let mut p=Document::from_text("javascript:alert(1) https://example.com").paragraphs.remove(0);mark_urls(&mut p);assert_eq!(p.runs.iter().filter(|r|r.style.link.is_some()).count(),1);
}

// A bounded review export: compare matching paragraphs with one uniformly styled
// run each. Output uses actual Word revision elements, not colored fake markup.
pub fn revision_copy(old:&Document,new:&Document)->io::Result<(Vec<u8>,usize)>{
 if !old.tables.is_empty()||!new.tables.is_empty()||old.paragraphs.len()!=new.paragraphs.len()||old.setup!=new.setup||old.parts!=new.parts{return Err(invalid("Review copy requires matching page setup, headers and paragraph count, with no tables."));}
 let bytes=encode_docx(new)?;let mut archive=ZipArchive::new(Cursor::new(bytes)).map_err(invalid)?;let mut xml=String::new();archive.by_name("word/document.xml").map_err(invalid)?.read_to_string(&mut xml)?;
 let d=roxmltree::Document::parse(&xml).map_err(invalid)?;let pars:Vec<_>=d.descendants().filter(|n|n.has_tag_name((W,"p"))).collect();if pars.len()!=new.paragraphs.len(){return Err(invalid("Unsupported comparison structure."));}
 let mut changes=vec![];let mut id=1;
 for (i,(a,b)) in old.paragraphs.iter().zip(&new.paragraphs).enumerate(){
  if a==b{continue;}if a.runs.len()!=1||b.runs.len()!=1||a.align!=b.align||a.spacing!=b.spacing||a.list!=b.list||a.heading!=b.heading||a.page_break_before!=b.page_break_before{return Err(invalid("Changed paragraphs must have one uniformly formatted run and identical paragraph formatting."));}
  let (a,b)=(&a.runs[0],&b.runs[0]);if a.style!=b.style||a.style.image.is_some()||a.style.link.is_some()||[&a.text,&b.text].iter().any(|s|s.contains("[[")||s.chars().any(char::is_control)){return Err(invalid("Review copy supports plain text changes with identical formatting only."));}
  let node=pars[i].children().find(|n|n.has_tag_name((W,"r"))).ok_or_else(||invalid("Missing revision text run"))?;let pr=node.children().find(|n|n.has_tag_name((W,"rPr"))).map(|n|&xml[n.range()]).unwrap_or("");
  let replacement=format!("<w:del w:id=\"{id}\" w:author=\"Rust Office\"><w:r>{pr}<w:delText xml:space=\"preserve\">{}</w:delText></w:r></w:del><w:ins w:id=\"{}\" w:author=\"Rust Office\"><w:r>{pr}<w:t xml:space=\"preserve\">{}</w:t></w:r></w:ins>",esc(&a.text),id+1,esc(&b.text));id+=2;changes.push((node.range(),replacement));
 }
 let count=changes.len();drop(d);if count==0{return Err(invalid("No supported text changes found."));}for(r,v)in changes.into_iter().rev(){xml.replace_range(r,&v);}
 let mut out=ZipWriter::new(Cursor::new(Vec::new()));let opts=SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
 for i in 0..archive.len(){let mut f=archive.by_index(i).map_err(invalid)?;let name=f.name().to_owned();out.start_file(&name,opts).map_err(invalid)?;if name=="word/document.xml"{out.write_all(xml.as_bytes())?;}else{io::copy(&mut f,&mut out)?;}}
 Ok((out.finish().map_err(invalid)?.into_inner(),count))
}
#[cfg(test)]#[test]fn revision_copy_markup(){let a=Document::from_text("Original line\nSame");let b=Document::from_text("Revised line\nSame");let(data,n)=revision_copy(&a,&b).unwrap();assert_eq!(n,1);let mut z=ZipArchive::new(Cursor::new(data)).unwrap();let mut s=String::new();z.by_name("word/document.xml").unwrap().read_to_string(&mut s).unwrap();assert!(s.contains("<w:del w:id=")&&s.contains("<w:ins w:id=")&&s.contains("Original line")&&s.contains("Revised line"));assert!(revision_copy(&a,&Document::from_text("More\nParagraphs\nHere")).is_err());}




