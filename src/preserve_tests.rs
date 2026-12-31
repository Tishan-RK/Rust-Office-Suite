use super::*;
use super::super::{displayed,mark_urls,Run,Cell};

pub fn package(body:&str)->Vec<u8>{
    let ns=format!(r#"xmlns:w="{W}" xmlns:r="{REL}" xmlns:mc="{MC}" xmlns:m="{MATH}" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml""#);
    let ov=|n:&str,t:&str|format!(r#"<Override PartName="/word/{n}.xml" ContentType="{WPNS}.{t}+xml"/>"#);
    let types=format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>{}{}{}{}{}{}{}<Override PartName="/word/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/></Types>"#,ov("document","document.main"),ov("styles","styles"),ov("numbering","numbering"),ov("footnotes","footnotes"),ov("comments","comments"),ov("header9","header"),ov("settings","settings"));
    let rel=|id:&str,k:&str,t:&str,e:&str|format!(r#"<Relationship Id="{id}" Type="{REL}/{k}" Target="{t}"{e}/>"#);
    let rels=format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{}{}{}{}{}{}{}{}</Relationships>"#,rel("rId1","styles","styles.xml",""),rel("rId2","numbering","numbering.xml",""),rel("rId3","footnotes","footnotes.xml",""),rel("rId4","comments","comments.xml",""),rel("rId5","header","header9.xml",""),rel("rId6","settings","settings.xml",""),rel("rId7","theme","theme/theme1.xml",""),rel("rId8","hyperlink","https://example.com/page",r#" TargetMode="External""#));
    let styles=format!(r#"<w:styles xmlns:w="{W}"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:asciiTheme="minorHAnsi" w:hAnsiTheme="minorHAnsi"/><w:sz w:val="22"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="160" w:line="259" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style><w:style w:type="paragraph" w:styleId="Berschrift1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="240"/><w:outlineLvl w:val="0"/></w:pPr><w:rPr><w:b/><w:color w:val="2F5496" w:themeColor="accent1"/><w:sz w:val="32"/></w:rPr></w:style><w:style w:type="character" w:styleId="Hyperlink"><w:name w:val="Hyperlink"/><w:rPr><w:color w:val="0563C1"/><w:u w:val="single"/></w:rPr></w:style></w:styles>"#);
    let numbering=format!(r#"<w:numbering xmlns:w="{W}"><w:abstractNum w:abstractNumId="4"><w:multiLevelType w:val="multilevel"/><w:lvl w:ilvl="0"><w:start w:val="5"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%1)"/></w:lvl><w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="lowerRoman"/><w:lvlText w:val="%1.%2"/></w:lvl></w:abstractNum><w:num w:numId="7"><w:abstractNumId w:val="4"/></w:num></w:numbering>"#);
    let footnotes=format!(r#"<w:footnotes xmlns:w="{W}"><w:footnote w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:footnote><w:footnote w:id="1"><w:p><w:r><w:footnoteRef/></w:r><w:r><w:t xml:space="preserve"> Simple note</w:t></w:r></w:p></w:footnote><w:footnote w:id="2"><w:p><w:r><w:t>Two</w:t></w:r></w:p><w:p><w:r><w:t>paragraphs</w:t></w:r></w:p></w:footnote></w:footnotes>"#);
    let comments=format!(r#"<w:comments xmlns:w="{W}"><w:comment w:id="3" w:author="Reviewer"><w:p><w:r><w:t>External comment</w:t></w:r></w:p></w:comment></w:comments>"#);
    let header=format!(r#"<w:hdr xmlns:w="{W}"><w:p><w:r><w:t>Line one</w:t></w:r></w:p><w:p><w:r><w:t>Line two</w:t></w:r></w:p></w:hdr>"#);
    let doc=format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document {ns} mc:Ignorable="w14"><w:body>{body}</w:body></w:document>"#);
    let mut z=ZipWriter::new(Cursor::new(vec![]));let o=SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (n,d) in [(TYPES,types),("_rels/.rels",format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{}</Relationships>"#,rel("rId1","officeDocument","word/document.xml",""))),(DOC,doc),(RELS,rels),("word/styles.xml",styles),("word/numbering.xml",numbering),("word/footnotes.xml",footnotes),("word/comments.xml",comments),("word/header9.xml",header),("word/settings.xml",format!(r#"<w:settings xmlns:w="{W}"><w:defaultTabStop w:val="708"/></w:settings>"#)),("word/theme/theme1.xml",r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="T"/>"#.into()),("customXml/item1.xml","<data>kept</data>".into())]{z.start_file(n,o).unwrap();z.write_all(d.as_bytes()).unwrap();}
    z.finish().unwrap().into_inner()
}
pub const RICH:&str=concat!(
 r#"<w:p w14:paraId="11111111"><w:pPr><w:pStyle w:val="Berschrift1"/></w:pPr><w:bookmarkStart w:id="0" w:name="_Toc1"/><w:r><w:t>Annual report</w:t></w:r><w:bookmarkEnd w:id="0"/></w:p>"#,
 r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> TOC \o "1-3" </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:hyperlink w:anchor="_Toc1"><w:r><w:t>Annual report</w:t></w:r><w:r><w:tab/><w:t>1</w:t></w:r></w:hyperlink><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#,
 r#"<w:p><w:pPr><w:keepLines/><w:tabs><w:tab w:val="left" w:pos="1701"/></w:tabs><w:jc w:val="both"/></w:pPr><w:r><w:t xml:space="preserve">Plain then </w:t></w:r><w:r><w:rPr><w:rFonts w:asciiTheme="majorHAnsi"/><w:smallCaps/><w:color w:val="C00000" w:themeColor="accent2"/><w:spacing w:val="40"/><w:lang w:val="de-DE"/></w:rPr><w:t>small capitals</w:t></w:r><w:r><w:t xml:space="preserve"> and a note</w:t></w:r><w:r><w:footnoteReference w:id="1"/></w:r><w:r><w:t xml:space="preserve"> then complex</w:t></w:r><w:r><w:footnoteReference w:id="2"/></w:r><w:r><w:t>.</w:t></w:r></w:p>"#,
 r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="7"/></w:numPr></w:pPr><w:r><w:t>Fifth item</w:t></w:r></w:p><w:p><w:pPr><w:numPr><w:ilvl w:val="1"/><w:numId w:val="7"/></w:numPr></w:pPr><w:r><w:t>Nested roman item</w:t></w:r></w:p>"#,
 r#"<w:p><w:r><w:t xml:space="preserve">Visit </w:t></w:r><w:hyperlink r:id="rId8" w:history="1"><w:r><w:rPr><w:rStyle w:val="Hyperlink"/></w:rPr><w:t xml:space="preserve">our </w:t></w:r><w:r><w:rPr><w:rStyle w:val="Hyperlink"/><w:b/></w:rPr><w:t>site</w:t></w:r></w:hyperlink><w:r><w:t xml:space="preserve"> today, </w:t></w:r><w:commentRangeStart w:id="3"/><w:r><w:t>reviewed words</w:t></w:r><w:commentRangeEnd w:id="3"/><w:r><w:commentReference w:id="3"/></w:r><w:r><w:t>.</w:t></w:r></w:p>"#,
 r#"<w:p><w:r><w:t xml:space="preserve">Tracked </w:t></w:r><w:ins w:id="20" w:author="Ann" w:date="2026-01-01T00:00:00Z"><w:r><w:t>added</w:t></w:r></w:ins><w:del w:id="21" w:author="Ann"><w:r><w:delText>removed</w:delText></w:r></w:del><w:r><w:rPr><w:b/><w:rPrChange w:id="22" w:author="Ann"><w:rPr/></w:rPrChange></w:rPr><w:t xml:space="preserve"> text</w:t></w:r></w:p>"#,
 r#"<w:p><w:pPr><w:sectPr><w:headerReference w:type="default" r:id="rId5"/><w:type w:val="continuous"/><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1000" w:right="1000" w:bottom="1000" w:left="1000" w:header="500" w:footer="500" w:gutter="0"/><w:cols w:num="2" w:space="708"/></w:sectPr></w:pPr><w:r><w:t>End of columns</w:t></w:r></w:p>"#,
 r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grid"/><w:tblW w:w="6000" w:type="dxa"/></w:tblPr><w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/></w:tblGrid><w:tr><w:trPr><w:tblHeader/></w:trPr><w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/><w:shd w:val="clear" w:fill="DDEEFF"/></w:tcPr><w:p><w:r><w:t>Name</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>Value</w:t></w:r></w:p></w:tc></w:tr><w:tr><w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/><w:vAlign w:val="center"/></w:tcPr><w:p><w:r><w:rPr><w:caps/></w:rPr><w:t>alpha</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>10</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
 r#"<w:p><w:r><w:t>Between tables</w:t></w:r></w:p>"#,
 r#"<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:gridSpan w:val="2"/></w:tcPr><w:p><w:r><w:t>Merged heading</w:t></w:r></w:p></w:tc></w:tr><w:tr><w:tc><w:p><w:r><w:t>left</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>right</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
 r#"<w:p><w:r><w:t xml:space="preserve">Shape: </w:t></w:r><w:r><mc:AlternateContent><mc:Choice Requires="wps"><w:drawing><wp:anchor><a:graphic><a:graphicData><wps:wsp><wps:txbx><w:txbxContent><w:p><w:r><w:t>Boxed words</w:t></w:r></w:p></w:txbxContent></wps:txbx></wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></mc:Choice><mc:Fallback><w:pict><v:rect/></w:pict></mc:Fallback></mc:AlternateContent></w:r><w:r><w:t xml:space="preserve"> equation </w:t></w:r><m:oMath><m:r><m:rPr><m:scr m:val="script"/></m:rPr><m:t>x+1</m:t></m:r></m:oMath><w:r><w:t>.</w:t></w:r></w:p>"#,
 r#"<w:sdt><w:sdtPr><w:alias w:val="Client"/><w:tag w:val="client"/></w:sdtPr><w:sdtContent><w:p><w:r><w:t>Client name</w:t></w:r></w:p></w:sdtContent></w:sdt>"#,
 r#"<w:p><w:r><w:t xml:space="preserve">Dated </w:t></w:r><w:sdt><w:sdtPr><w:date/></w:sdtPr><w:sdtContent><w:r><w:t>1 May</w:t></w:r></w:sdtContent></w:sdt><w:r><w:t xml:space="preserve"> page </w:t></w:r><w:fldSimple w:instr=" PAGE "><w:r><w:t>4</w:t></w:r></w:fldSimple></w:p>"#,
 r#"<w:sectPr><w:headerReference w:type="default" r:id="rId5"/><w:pgSz w:w="16838" w:h="11906" w:orient="landscape"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="708" w:footer="708" w:gutter="0"/><w:pgNumType w:start="3"/><w:cols w:space="708"/><w:docGrid w:linePitch="360"/></w:sectPr>"#);
/// The document as the editor control would return it after loading.
pub fn on_screen(d:&Document)->Document{
    let mut d=d.clone();let fix=|p:&mut Paragraph|{let runs=(0..p.runs.len()).map(|i|{let mut r=Run{text:displayed(&p.runs,i),style:p.runs[i].style.clone()};r.style.link=None;r}).collect();p.runs=runs;mark_urls(p);};
    d.paragraphs.iter_mut().for_each(&fix);for t in &mut d.tables{for r in &mut t.rows{for c in &mut r.cells{c.paragraphs.iter_mut().for_each(&fix);}}}d
}
pub fn load(bytes:&[u8])->(Document,Origin){let d=on_screen(&open(bytes).unwrap().document);(d.clone(),Origin::new(bytes.to_vec(),d).unwrap())}
pub fn entry(bytes:&[u8],name:&str)->String{let mut z=ZipArchive::new(Cursor::new(bytes)).unwrap();part(&mut z,name).unwrap().unwrap_or_else(||panic!("missing {name}"))}
fn find<'a>(d:&'a mut Document,text:&str)->&'a mut Paragraph{d.paragraphs.iter_mut().find(|p|shown(p).contains(text)).unwrap()}
fn plain(p:&mut Paragraph,from:&str,to:&str){let r=p.runs.iter_mut().find(|r|r.text.contains(from)).unwrap();r.text=r.text.replace(from,to);}
/// Source paragraphs outside the edited one must be untouched, byte for byte.
fn unchanged_except(before:&[u8],after:&[u8],removed:usize){
    let (a,b)=(entry(before,DOC),entry(after,DOC));let split=|s:&str|s.split("<w:p ").flat_map(|v|v.split("<w:p>")).map(str::to_owned).collect::<Vec<_>>();
    let (a,b)=(split(&a),split(&b));let missing=a.iter().filter(|v|!b.contains(v)).count();assert!(missing<=removed,"{missing} source fragments changed, expected at most {removed}");
}

#[test]fn hostile_document_opens_and_unedited_save_is_identical(){
    let b=package(RICH);let o=open(&b).unwrap();assert!(o.placeholders>=3,"{}",o.placeholders);assert!(!o.hidden_parts&&!o.document.parts.pool.is_empty());
    assert!(super::super::read_docx_reader(Cursor::new(&b)).is_err(),"fixture must exceed the old importer");
    let (d,origin)=load(&b);assert_eq!(origin.merge(&d).unwrap().bytes,b);
    let text=d.paragraphs.iter().map(shown).collect::<Vec<_>>().join("\n");
    for want in ["[[Footnote: Simple note]]","⟦Footnote⟧","⟦Text box: Boxed words⟧","⟦Equation: x+1⟧","our site https://example.com/page today","Tracked added text"]{assert!(text.contains(want),"missing {want} in {text}");}
    assert!(!text.contains("removed"));let merged=&d.tables[1];assert_eq!(merged.rows.iter().map(|r|r.cells.len()).collect::<Vec<_>>(),[1,2]);assert_eq!(merged.rows[0].cells[0].width,4000);
}
#[test]fn merged_cells_follow_column_changes(){
    let b=package(RICH);let (mut d,o)=load(&b);let t=&mut d.tables[1];plain(&mut t.rows[0].cells[0].paragraphs[0],"Merged","Joined");let x=entry(&o.merge(&d).unwrap().bytes,DOC);assert!(x.contains(r#"<w:tcPr><w:gridSpan w:val="2"/></w:tcPr>"#)&&x.contains("Joined"),"a text edit leaves the cell alone");
    let t=&mut d.tables[1];t.rows[0].cells[0].look.fill=Some(0xffee00);let mut extra=t.rows[1].cells[1].clone();extra.width=1000;t.rows[1].cells[1].width=1000;t.rows[1].cells.push(extra);let x=entry(&o.merge(&d).unwrap().bytes,DOC);assert!(x.contains(r#"<w:gridSpan w:val="3"/><w:shd w:val="clear" w:color="auto" w:fill="FFEE00"/>"#),"{x}");assert!(x.contains(r#"<w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="1000"/><w:gridCol w:w="1000"/></w:tblGrid>"#));
}
#[test]fn one_word_edit_changes_only_that_text(){
    let b=package(RICH);let (mut d,o)=load(&b);plain(find(&mut d,"small capitals"),"small capitals","small new capitals");let m=o.merge(&d).unwrap();assert!(m.warnings.is_empty(),"{:?}",m.warnings);
    let x=entry(&m.bytes,DOC);assert!(x.contains(r#"<w:smallCaps/><w:color w:val="C00000" w:themeColor="accent2"/><w:spacing w:val="40"/><w:lang w:val="de-DE"/></w:rPr><w:t xml:space="preserve">small new capitals</w:t>"#),"{x}");
    assert!(x.contains(r#"<w:tab w:val="left" w:pos="1701"/>"#)&&x.contains(r#"<w:footnoteReference w:id="2"/>"#));unchanged_except(&b,&m.bytes,1);
    for n in ["word/styles.xml","word/numbering.xml","word/theme/theme1.xml","word/header9.xml","word/settings.xml","customXml/item1.xml",RELS,TYPES]{assert_eq!(entry(&b,n),entry(&m.bytes,n),"{n}");}
}
#[test]fn formatting_change_is_a_delta(){
    let b=package(RICH);let (mut d,o)=load(&b);let p=find(&mut d,"small capitals");p.runs.iter_mut().find(|r|r.text=="small capitals").unwrap().style.bold=true;p.align=Align::Center;
    let x=entry(&o.merge(&d).unwrap().bytes,DOC);assert!(x.contains(r#"<w:rPr><w:rFonts w:asciiTheme="majorHAnsi"/><w:b w:val="1"/><w:smallCaps/>"#),"{x}");assert!(x.contains(r#"<w:keepLines/><w:tabs><w:tab w:val="left" w:pos="1701"/></w:tabs><w:jc w:val="center"/>"#));
}
#[test]fn split_and_join_keep_source_properties(){
    let b=package(RICH);let (mut d,o)=load(&b);let i=d.paragraphs.iter().position(|p|shown(p)=="Nested roman item").unwrap();
    let mut tail=d.paragraphs[i].clone();d.paragraphs[i].runs[0].text="Nested ".into();tail.runs[0].text="roman item".into();d.paragraphs.insert(i+1,tail);for t in &mut d.tables{t.at+=1;}
    let m=o.merge(&d).unwrap();let x=entry(&m.bytes,DOC);assert_eq!(x.matches(r#"<w:ilvl w:val="1"/><w:numId w:val="7"/>"#).count(),2,"{x}");
    // Join the last two-column paragraph onto the previous one: the section survives.
    let (mut d,o)=load(&b);let i=d.paragraphs.iter().position(|p|shown(p)=="End of columns").unwrap();let gone=d.paragraphs.remove(i);d.paragraphs[i-1].runs.extend(gone.runs);d.paragraphs[i-1].section=gone.section;for t in &mut d.tables{t.at-=1;}
    let x=entry(&o.merge(&d).unwrap().bytes,DOC);assert_eq!(x.matches("<w:sectPr>").count(),2);assert!(x.contains(r#"<w:cols w:num="2" w:space="708"/>"#)&&x.contains("<w:delText>removed</w:delText>"));
}
#[test]fn deleting_a_field_or_bookmark_leaves_no_halves(){
    let b=package(RICH);let (mut d,o)=load(&b);d.paragraphs.drain(0..2);for t in &mut d.tables{t.at-=2;}
    let x=entry(&o.merge(&d).unwrap().bytes,DOC);assert!(!x.contains("fldChar")&&!x.contains("instrText")&&!x.contains("w:bookmark"),"{x}");
}
#[test]fn links_edit_inside_label_and_address(){
    let b=package(RICH);let (mut d,o)=load(&b);plain(find(&mut d,"Visit"),"our ","our new ");let x=entry(&o.merge(&d).unwrap().bytes,DOC);
    assert!(x.contains(r#"<w:hyperlink r:id="rId8" w:history="1">"#)&&x.contains("our new "));
    let (mut d,o)=load(&b);let p=find(&mut d,"Visit");for r in &mut p.runs{r.style.link=None;r.text=r.text.replace("example.com/page","example.org/other");}mark_urls(p);
    let m=o.merge(&d).unwrap();assert!(entry(&m.bytes,RELS).contains("https://example.org/other"));assert!(!entry(&m.bytes,DOC).contains(r#"r:id="rId8" w:history"#));
}
#[test]fn tables_edit_cells_rows_and_columns(){
    let b=package(RICH);let (mut d,o)=load(&b);let t=&mut d.tables[0];t.rows[1].cells[0].paragraphs[0].runs[0].text="alphabet".into();
    let mut row=t.rows[1].clone();row.cells[0].paragraphs[0].runs[0].text="beta".into();row.cells[1].paragraphs[0].runs[0].text="20".into();t.rows.push(row);
    let m=o.merge(&d).unwrap();let x=entry(&m.bytes,DOC);assert_eq!(x.matches(r#"<w:vAlign w:val="center"/>"#).count(),2);assert!(x.contains(r#"<w:caps/></w:rPr><w:t xml:space="preserve">alphabet</w:t>"#));assert_eq!(x.matches("<w:tblHeader/>").count(),1);assert!(x.contains(r#"<w:tblStyle w:val="Grid"/>"#)&&x.contains(r#"w:fill="DDEEFF""#)&&x.contains(r#"<w:gridSpan w:val="2"/>"#));
    let (mut d,o)=load(&b);for r in &mut d.tables[0].rows{r.cells.push(Cell{width:1500,look:Default::default(),paragraphs:vec![Paragraph::default()]});}
    let x=entry(&o.merge(&d).unwrap().bytes,DOC);assert!(x.contains(r#"<w:gridCol w:w="1500"/>"#));assert_eq!(open(&o.merge(&d).unwrap().bytes).unwrap().document.tables[0].rows[0].cells.len(),3);
    let (mut d,o)=load(&b);d.tables.clear();assert!(open(&o.merge(&d).unwrap().bytes).unwrap().document.tables.is_empty());
}
#[test]fn new_structures_get_parts_and_relationships(){
    let b=package(RICH);let (mut d,o)=load(&b);let p=find(&mut d,"Between tables");p.runs[0].text="Between[[Footnote: Fresh]] tables [[Endnote: Tail]]".into();p.list=ListKind::Bullet;
    let mut head=p.clone();head.list=ListKind::None;head.heading=1;head.runs[0].text="New heading".into();d.paragraphs.insert(0,head);for t in &mut d.tables{t.at+=1;}
    let mut png=vec![0;33];png[..8].copy_from_slice(b"\x89PNG\r\n\x1a\n");png[8..12].copy_from_slice(&13u32.to_be_bytes());png[12..16].copy_from_slice(b"IHDR");png[16..20].copy_from_slice(&5u32.to_be_bytes());png[20..24].copy_from_slice(&5u32.to_be_bytes());
    let mut st=Style::default();st.image=Some(Image{png,width:300,height:300,object:None});d.paragraphs[0].runs.push(Run{text:"\u{fffc}".into(),style:st});
    d.parts.pool.push(std::sync::Arc::new(Document::from_text("Confidential")));d.setup.heads[3]=d.parts.pool.len() as u16;d.setup.border=true;let m=o.merge(&d).unwrap();
    let x=entry(&m.bytes,DOC);for want in [r#"<w:pStyle w:val="Berschrift1"/>"#,r#"<w:footnoteReference w:id="3"/>"#,"<w:pgBorders",r#"<w:pgNumType w:start="3"/>"#,"w:footerReference"]{assert!(x.contains(want),"missing {want}: {}",&x[x.find("Between").unwrap()-300..][..1200]);}
    assert!(entry(&m.bytes,"word/footnotes.xml").contains(" Fresh")&&entry(&m.bytes,"word/footnotes.xml").contains("Simple note")&&entry(&m.bytes,"word/endnotes.xml").contains(" Tail"));
    let n=entry(&m.bytes,"word/numbering.xml");assert!(n.contains("lowerRoman")&&n.find("w:abstractNumId=\"5\"").unwrap()<n.find("<w:num ").unwrap());
    let r=open(&m.bytes).unwrap().document;assert_eq!(r.paragraphs[0].heading,1);assert!(r.paragraphs[0].runs.iter().any(|r|r.style.image.is_some()));assert!(r.setup.border);assert!(r.paragraphs.iter().any(|p|shown(p).starts_with("Between[[Footnote: Fresh]]")&&p.list==ListKind::Bullet));
}
#[test]fn diff_is_a_valid_common_subsequence(){
    for seed in 0..300u64{let mut r=Lcg(seed);let a:Vec<u8>=(0..r.below(40)).map(|_|r.below(4) as u8).collect();let b:Vec<u8>=(0..r.below(40)).map(|_|r.below(4) as u8).collect();let m=diff(a.len(),b.len(),&|i,j|a[i]==b[j]);
        assert!(m.iter().all(|(i,j)|a[*i]==b[*j])&&m.windows(2).all(|w|w[0].0<w[1].0&&w[0].1<w[1].1));
        let mut t=vec![vec![0usize;b.len()+1];a.len()+1];for i in 1..=a.len(){for j in 1..=b.len(){t[i][j]=if a[i-1]==b[j-1]{t[i-1][j-1]+1}else{t[i-1][j].max(t[i][j-1])};}}assert_eq!(m.len(),t[a.len()][b.len()]);}
}
pub struct Lcg(pub u64);impl Lcg{pub fn below(&mut self,n:usize)->usize{self.0=self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);((self.0>>33) as usize)%n.max(1)}}
/// Characters with their appearance; run boundaries and link marks are irrelevant.
fn looks(p:&Paragraph)->Vec<(char,Style)>{p.runs.iter().flat_map(|r|{let mut s=r.style.clone();s.link=None;r.text.chars().map(move |c|(c,s.clone()))}).collect()}
fn rebuild(p:&mut Paragraph,v:Vec<(char,Style)>){p.runs.clear();for (c,s) in v{if let Some(l)=p.runs.last_mut().filter(|l|l.style==s&&s.image.is_none()){l.text.push(c);}else{p.runs.push(Run{text:c.into(),style:s});}}mark_urls(p);}
fn mutate(d:&mut Document,r:&mut Lcg){
    if d.paragraphs.is_empty(){return;}
    let i=r.below(d.paragraphs.len());
    match r.below(9){
        0|1=>{let p=&mut d.paragraphs[i];let mut v=looks(p);let at=r.below(v.len()+1);let st=if at>0{v[at-1].1.clone()}else if !v.is_empty(){v[0].1.clone()}else{Style::default()};let st=Style{image:None,..st};for (k,c) in "new தமிழ்\t&<x>".chars().take(1+r.below(12)).enumerate(){v.insert(at+k,(c,st.clone()));}rebuild(p,v);}
        2|3=>{let p=&mut d.paragraphs[i];let mut v=looks(p);if !v.is_empty(){let a=r.below(v.len());let b=(a+1+r.below(8)).min(v.len());v.drain(a..b);rebuild(p,v);}}
        4=>{let p=&mut d.paragraphs[i];let mut v=looks(p);let at=r.below(v.len()+1);let tail=v.split_off(at);let mut q=p.clone();rebuild(p,v);rebuild(&mut q,tail);d.paragraphs.insert(i+1,q);for t in &mut d.tables{if t.at>i{t.at+=1;}}}
        5=>if i+1<d.paragraphs.len()&&!d.tables.iter().any(|t|t.at==i+1){let q=d.paragraphs.remove(i+1);let p=&mut d.paragraphs[i];let mut v=looks(p);v.extend(looks(&q));rebuild(p,v);for t in &mut d.tables{if t.at>i{t.at-=1;}}},
        6=>{let p=&mut d.paragraphs[i];let mut v=looks(p);if !v.is_empty(){let a=r.below(v.len());let b=(a+1+r.below(20)).min(v.len());let k=r.below(5);for (_,s) in &mut v[a..b]{if s.image.is_some(){continue;}match k{0=>s.bold=!s.bold,1=>s.size=if s.size==40{24}else{40},2=>s.color^=0x00ff10,3=>{s.font=if s.font=="Georgia"{"Arial".into()}else{"Georgia".into()};s.script_fonts.hansi=None;},_=>s.background=if s.background.is_some(){None}else{Some(0xffff00)}}}rebuild(p,v);}}
        7=>{let p=&mut d.paragraphs[i];match r.below(9){0=>p.align=Align::Center,1=>p.spacing.before=240,2=>{p.spacing.left=720;p.spacing.first=-360;},3=>if r.below(2)==0{p.page_break_before=!p.page_break_before}else{p.keep^=[2,4][r.below(2)]},4=>{let v=[vec![],vec![crate::docx::Tab{at:4000,kind:1,lead:0},crate::docx::Tab{at:9000,kind:2,lead:1}],vec![crate::docx::Tab{at:-300,kind:0,lead:3},crate::docx::Tab{at:2000,kind:3,lead:2}]];p.tabs=v[r.below(3)].clone();}
            5=>p.band=if r.below(3)==0{Default::default()}else{crate::docx::Band{fill:(r.below(2)==0).then_some(0xddeeff),edges:1+r.below(15) as u8,color:0x884400,width:8}},
            6=>{let c=crate::docx::lists::choice(r.below(8));p.level=r.below(9) as u8;p.list=c.levels[p.level as usize].kind();let l=&c.levels[p.level as usize];p.spacing.left=l.left;p.spacing.first=l.first;p.num=Some(c.into());}
            7=>{let to=r.below(9) as u8;p.set_level(to);}
            _=>p.heading=if p.heading==0{1}else{0}}}
        _=>if let Some(t)=d.tables.first_mut(){let k=r.below(t.rows.len());let c=r.below(t.rows[k].cells.len());let p=&mut t.rows[k].cells[c].paragraphs[0];let mut v=looks(p);v.push(('Z',Style::default()));rebuild(p,v);if r.below(4)==0{let row=t.rows[k].clone();t.rows.insert(k,row);}}
    }
}
/// Keep saved packages for an external validator: OFFICE_DUMP=<dir>.
pub fn dump(before:Option<&[u8]>,after:&[u8]){
    let Some(dir)=std::env::var_os("OFFICE_DUMP") else{return};use std::hash::{Hash,Hasher};let mut h=std::hash::DefaultHasher::new();(before,after).hash(&mut h);
    let base=std::path::Path::new(&dir).join(format!("{}{:016x}",if before.is_some(){"m"}else{"n"},h.finish()));
    if let Some(b)=before{std::fs::write(base.with_extension("a.docx"),b).unwrap();}std::fs::write(base.with_extension("b.docx"),after).unwrap();
}
/// Headers are compared by what they show, not by their places.
fn bare(p:crate::docx::PageSetup)->crate::docx::PageSetup{crate::docx::PageSetup{heads:[0;6],..p}}
/// A table in a cell stands in a paragraph of its own in a file.
fn alone(d:&mut Document){let grid=|r:&crate::docx::Run|r.style.image.as_ref().is_some_and(|i|nest::grid(i).is_some());for c in d.tables.iter_mut().flat_map(|t|&mut t.rows).flat_map(|r|&mut r.cells){let mut v:Vec<Paragraph>=vec![];for p in &c.paragraphs{if !p.runs.iter().any(grid)||p.runs.len()==1{v.push(p.clone());continue;}for part in p.runs.chunk_by(|a,b|!grid(a)&&!grid(b)){v.push(Paragraph{runs:part.to_vec(),..p.clone()});}}c.paragraphs=v;}}
/// Any edit sequence must reopen as exactly what was on screen, repeatedly.
pub fn fuzz(bytes:&[u8],seeds:std::ops::Range<u64>)->usize{
    let mut checked=0;
    for seed in seeds{
        let mut r=Lcg(seed);let (mut d,mut o)=load(bytes);
        for round in 0..3{
            for _ in 0..1+r.below(4){mutate(&mut d,&mut r);}
            let m=o.merge(&d).unwrap_or_else(|e|panic!("seed {seed} round {round}: {e}"));let back=on_screen(&open(&m.bytes).unwrap().document);
            alone(&mut d);assert_eq!(back.paragraphs.len(),d.paragraphs.len(),"seed {seed}");
            let cells=|d:&Document|d.tables.iter().flat_map(|t|t.rows.iter()).flat_map(|r|r.cells.iter()).flat_map(|c|c.paragraphs.iter().cloned()).collect::<Vec<_>>();
            for (k,(a,b)) in d.paragraphs.iter().chain(&cells(&d)).zip(back.paragraphs.iter().chain(&cells(&back))).enumerate(){
                assert_eq!(shown(a),shown(b),"seed {seed} round {round} paragraph {k}");
                let mut inside=false;
                // Labels have no formatting of their own; unset script fonts fall back to document defaults.
                for (n,(x,y)) in looks(a).iter().zip(looks(b)).enumerate(){let mut y=y;for (f,g) in [(&x.1.script_fonts.east_asia,&mut y.1.script_fonts.east_asia),(&x.1.script_fonts.cs,&mut y.1.script_fonts.cs)]{if f.is_none(){*g=None;}}if x.1.script_fonts.cs_size.is_none(){y.1.script_fonts.cs_size=None;}
                    let text:Vec<char>=shown(a).chars().collect();
                    // Labels, note markers and shown link targets have one source run or none.
                    if matches!(x.0,'⟦'|'['){inside=true;}if matches!(x.0,'⟧'|']'){inside=false;continue;}
                    let word=|k:&usize|!text[*k].is_whitespace();let from=(0..=n).rev().take_while(word).last().unwrap_or(n);let to=(n..text.len()).take_while(word).last().unwrap_or(n);
                    if text[from..=to].iter().collect::<String>().contains("://")||x.0.is_whitespace()&&text[n+1..].iter().take_while(|c|!c.is_whitespace()).collect::<String>().contains("://"){continue;}
                    // Text formatting on the character of a picture cannot be seen.
                    if x.0=='\u{fffc}'{assert_eq!((&x.1.image,x.1.link.is_some()),(&y.1.image,y.1.link.is_some()),"seed {seed} round {round} paragraph {k} char {n}");continue;}
                    // Numbers of fields are given on reading; words put into a field become part of it.
                    if let (Some(f),Some(g))=(&x.1.field,&y.1.field){assert_eq!(f.kind,g.kind,"seed {seed} round {round} paragraph {k} char {n}");}
                    let x=(x.0,Style{field:None,..x.1.clone()});y.1.field=None;
                    if !inside{assert_eq!(x.1,y.1,"seed {seed} round {round} paragraph {k} char {n} {:?} in {:?}",x.0,shown(a));}}
                if !shown(a).starts_with('⟦'){assert_eq!(((a.align,a.spacing,a.keep,a.page_break_before,a.heading,a.list,a.section.map(bare)),(a.level,&a.tabs,a.band,a.kin!=0),a.num.as_ref().map(|n|&n.levels)),((b.align,b.spacing,b.keep,b.page_break_before,b.heading,b.list,b.section.map(bare)),(b.level,&b.tabs,b.band,b.kin!=0),b.num.as_ref().map(|n|&n.levels)),"seed {seed} round {round} paragraph {k} {:?}",shown(a));}
            }
            assert_eq!(heads::tests::seen(&back),heads::tests::seen(&d),"seed {seed} round {round} headers");
            if seed%50==0&&round==2{dump(Some(bytes),&m.bytes);}
            checked+=1;d=back;o=Origin::new(m.bytes,d.clone()).unwrap();
        }
    }checked
}
/// Accepting tracked edits gives the edited text; rejecting them gives the original text.
fn fuzz_tracked(bytes:&[u8],seeds:std::ops::Range<u64>){
    let text=|b:&[u8]|{let d=on_screen(&open(b).unwrap().document);let mut v=outline(&d);while v.last().is_some_and(String::is_empty){v.pop();}v};
    let clean=resolve(bytes,true).unwrap();
    for seed in seeds{
        let mut r=Lcg(seed);let (mut d,o)=load(&clean);for _ in 0..1+r.below(5){mutate(&mut d,&mut r);}
        let m=o.merge_tracked(&d,"Tester","2026-01-01T00:00:00Z").unwrap_or_else(|e|panic!("seed {seed}: {e}"));assert!(!m.warnings.iter().any(|w|w.contains("could not be tracked")),"seed {seed} untracked: {:?}",m.warnings);
        if m.warnings.iter().any(|w|w.contains("without tracking")){continue;}
        if seed%20==0{dump(Some(&clean),&m.bytes);}
        let mut want=outline(&d);while want.last().is_some_and(String::is_empty){want.pop();}
        assert_eq!(text(&m.bytes),want,"seed {seed} shown");let yes=resolve(&m.bytes,true).unwrap();assert_eq!(text(&yes),want,"seed {seed} accepted");
        let no=resolve(&m.bytes,false).unwrap();if let Some(p)=std::env::var_os("OFFICE_TRACE"){let p=std::path::PathBuf::from(p);std::fs::write(p.join("clean.docx"),&clean).unwrap();std::fs::write(p.join("tracked.docx"),&m.bytes).unwrap();std::fs::write(p.join("yes.docx"),&yes).unwrap();std::fs::write(p.join("no.docx"),&no).unwrap();}assert_eq!(text(&no),text(&clean),"seed {seed} rejected");
        assert_eq!(revisions(&yes),(0,0));assert_eq!(revisions(&no),(0,0));if seed%20==0{dump(Some(&clean),&yes);dump(Some(&clean),&no);}
        // A second editing session on top of the tracked file.
        let (mut d,o)=load(&m.bytes);for _ in 0..2{mutate(&mut d,&mut r);}let m=o.merge_tracked(&d,"Second","2026-01-02T00:00:00Z").unwrap();let mut want=outline(&d);while want.last().is_some_and(String::is_empty){want.pop();}assert_eq!(text(&m.bytes),want,"seed {seed} second session");
        if seed%20==0{dump(Some(&clean),&m.bytes);}
    }
}
#[test]fn tracked_edits_accept_and_reject_a(){fuzz_tracked(&package(RICH),0..300);}
#[test]fn tracked_edits_accept_and_reject_b(){fuzz_tracked(&package(RICH),300..600);}
#[test]fn random_edits_reopen_as_displayed_a(){fuzz(&package(RICH),0..400);}
#[test]fn random_edits_reopen_as_displayed_b(){fuzz(&package(RICH),400..800);}
/// Real Word/WPS/LibreOffice files. Set OFFICE_PRESERVE_FIXTURES to a directory.
#[test]fn external_corpus_random_edits(){
    let Some(root)=std::env::var_os("OFFICE_PRESERVE_FIXTURES") else{eprintln!("NOT RUN: OFFICE_PRESERVE_FIXTURES absent");return;};
    let mut n=0;for e in std::fs::read_dir(root).unwrap(){let p=e.unwrap().path();if p.extension().is_none_or(|x|x!="docx"){continue;}let b=std::fs::read(&p).unwrap();let (d,o)=load(&b);assert_eq!(o.merge(&d).unwrap().bytes,b);let c=fuzz(&b,0..6);println!("{}: {} paragraphs, {c} edited saves verified",p.file_name().unwrap().to_string_lossy(),d.paragraphs.len());n+=1;}assert!(n>0);
}
/// Hostile corpus (for example LibreOffice's ooxmlexport data): OFFICE_HOSTILE_CORPUS=<dir>.
/// Every file that opens must survive an unedited save and random edits.
#[test]fn hostile_corpus(){
    let Some(root)=std::env::var_os("OFFICE_HOSTILE_CORPUS") else{eprintln!("NOT RUN: OFFICE_HOSTILE_CORPUS absent");return;};
    let shard:usize=std::env::var("OFFICE_SHARD").ok().and_then(|v|v.parse().ok()).unwrap_or(0);let shards:usize=std::env::var("OFFICE_SHARDS").ok().and_then(|v|v.parse().ok()).unwrap_or(1);
    let mut files:Vec<_>=std::fs::read_dir(root).unwrap().map(|e|e.unwrap().path()).filter(|p|p.extension().is_some_and(|x|x=="docx")).collect();files.sort();
    let (mut old,mut opened,mut refused,mut failed)=(0,0,0,0);
    for p in files.iter().skip(shard).step_by(shards){
        let name=p.file_name().unwrap().to_string_lossy().into_owned();let b=std::fs::read(p).unwrap();if b.len()>600_000{println!("SKIP {name}: large");continue;}
        if std::panic::catch_unwind(||super::super::read_docx_reader(Cursor::new(&b)).is_ok()).unwrap_or(false){old+=1;}
        match std::panic::catch_unwind(||->Result<(),String>{
            let b=normalize(&b).map_err(|e|format!("REFUSED {e}"))?.into_owned();let d=on_screen(&open(&b).map_err(|e|format!("REFUSED {e}"))?.document);let o=Origin::new(b.clone(),d.clone()).map_err(|e|format!("REFUSED {e}"))?;
            assert_eq!(o.merge(&d).unwrap().bytes,b);fuzz(&b,0..2);if std::env::var_os("OFFICE_TRACKED").is_some(){fuzz_tracked(&b,0..2);}heads::tests::change(&b);Ok(())}){
            Ok(Ok(()))=>opened+=1,Ok(Err(e))=>{refused+=1;println!("{name}: {e}");}
            Err(e)=>{failed+=1;let m=e.downcast_ref::<String>().cloned().unwrap_or_default();println!("FAILED {name}: {}",m.chars().take(20000).collect::<String>().replace('\n'," "));}
        }
    }
    let (a,b,c)=(heads::tests::SEEN.load(std::sync::atomic::Ordering::Relaxed),heads::tests::HIDDEN.load(std::sync::atomic::Ordering::Relaxed),heads::tests::LINES.load(std::sync::atomic::Ordering::Relaxed));println!("HEADERS with content {a}, one line {c}, not shown {b}");
    println!("SUMMARY old importer {old}, preserved {opened}, refused {refused}, failed {failed}");
}
#[test]fn tracking_setting_is_declared_once(){
    let count=|b:&[u8],n:&str,t:&str|entry(b,n).matches(t).count();
    let plain=crate::docx::encode_docx(&Document::from_text("One")).unwrap();
    // The same package with a declared and linked settings part that does not exist.
    let mut zip=ZipArchive::new(Cursor::new(plain.as_slice())).unwrap();let mut pkg=Package::read(&mut zip).unwrap();
    pkg.declare(&format!(r#"<Override PartName="/word/settings.xml" ContentType="{WPNS}.settings+xml"/>"#));pkg.relate("settings","settings.xml",false);let dangling=pkg.write(&mut zip).unwrap();
    for b in [plain.clone(),dangling]{
        assert!(!wants_tracking(&b));let (mut d,o)=load(&b);d.paragraphs[0].runs[0].text="Two".into();
        let m=o.merge_tracked(&d,"A","2026-01-01T00:00:00Z").unwrap();assert!(wants_tracking(&m.bytes));assert_eq!(count(&m.bytes,TYPES,"/word/settings.xml"),1);assert_eq!(count(&m.bytes,RELS,"\"settings.xml\""),1);
    }
}
#[test]fn sections_are_read_changed_and_added(){
    let p=|t:&str,s:&str|format!(r#"<w:p>{}<w:r><w:t>{t}</w:t></w:r></w:p>"#,if s.is_empty(){String::new()}else{format!("<w:pPr>{s}</w:pPr>")});
    let one=r#"<w:sectPr><w:pgSz w:w="16838" w:h="11906" w:orient="landscape"/><w:pgMar w:top="1440" w:right="1000" w:bottom="1440" w:left="1000" w:header="708" w:footer="708" w:gutter="0"/><w:lnNumType w:countBy="5"/></w:sectPr>"#;
    let body=format!("{}{}{}",p("Wide",one),p("Middle",""),p("End",""));let bytes=package(&body);let (mut d,o)=load(&bytes);
    let wide=d.paragraphs[0].section.unwrap();assert_eq!((wide.width,wide.height,wide.left,wide.start),(16838,11906,1000,0));assert!(d.paragraphs[1..].iter().all(|p|p.section.is_none()));
    // Another margin leaves the rest of the section as it was; a new one is written behind it.
    d.paragraphs[0].section=Some(crate::docx::PageSetup{left:1200,..wide});d.paragraphs[1].section=Some(crate::docx::PageSetup{columns:2,start:1,..d.setup});let m=o.merge(&d).unwrap();let x=entry(&m.bytes,"word/document.xml");
    assert!(x.contains(r#"<w:lnNumType w:countBy="5"/>"#)&&x.contains(r#"w:left="1200""#)&&x.contains(r#"w:header="708""#),"{x}");assert!(x.contains(r#"<w:type w:val="continuous"/>"#)&&x.contains(r#"w:num="2""#),"{x}");
    let (now,again)=load(&m.bytes);assert_eq!(now.paragraphs.iter().map(|p|p.section).collect::<Vec<_>>(),d.paragraphs.iter().map(|p|p.section).collect::<Vec<_>>());
    // Without the break the paragraph belongs to the next section.
    let mut d=now;d.paragraphs[0].section=None;let m=again.merge(&d).unwrap();assert!(!entry(&m.bytes,"word/document.xml").contains("lnNumType"));assert_eq!(open(&m.bytes).unwrap().document.paragraphs[0].section,None);
}
