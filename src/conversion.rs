use std::{path::{Path,PathBuf},fs,io,process::{Command,Stdio},time::{Duration,Instant}};
use std::os::windows::process::CommandExt;
// The bridge runs only after explicit user invocation; no macros, no shell
// interpolation of filenames, no source overwrite. Requires installed Word.
const SCRIPT:&str=r#"
$ErrorActionPreference='Stop'
if (Get-Process WINWORD -ErrorAction SilentlyContinue) { throw 'Close Microsoft Word before running conversion; no existing Word session will be modified.' }
$word=$null; $doc=$null; $security=$null; $alerts=$null; $links=$null
try {
 $word=New-Object -ComObject Word.Application
 if ($word.Documents.Count -ne 0) { throw 'Word already has documents open; conversion cancelled.' }
 $word.Visible=$false
 $security=$word.AutomationSecurity; $alerts=$word.DisplayAlerts; $links=$word.Options.UpdateLinksAtOpen
 $word.AutomationSecurity=3; $word.DisplayAlerts=0; $word.Options.UpdateLinksAtOpen=$false
 $doc=$word.Documents.Open($env:ROS_CONVERT_IN,$false,$true,$false)
 $doc.SaveAs2($env:ROS_CONVERT_OUT,[int]$env:ROS_CONVERT_FORMAT)
 $doc.Close(0);$doc=$null
} finally {
 if($doc -ne $null){try{$doc.Close(0)}catch{}}
 if($word -ne $null){
 if($security -ne $null){try{$word.AutomationSecurity=$security;$word.DisplayAlerts=$alerts;$word.Options.UpdateLinksAtOpen=$links}catch{}}
 if($word.Documents.Count -eq 0){try{$word.Quit(0)}catch{}}
 [void][System.Runtime.InteropServices.Marshal]::ReleaseComObject($word)
 }
}
"#;
fn err(s:impl Into<String>)->io::Error{io::Error::other(s.into())}
pub fn convert(input:&Path,output:&Path,format:i32)->io::Result<()>{
 if output.exists(){return Err(err("Conversion destination already exists."));}
 let root=std::env::var_os("SystemRoot").ok_or_else(||err("Windows directory unavailable"))?;let ps=PathBuf::from(root).join("System32/WindowsPowerShell/v1.0/powershell.exe");
 let mut child=Command::new(ps).args(["-NoProfile","-NonInteractive","-STA","-Command",SCRIPT]).env("ROS_CONVERT_IN",input).env("ROS_CONVERT_OUT",output).env("ROS_CONVERT_FORMAT",format.to_string()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(0x08000000).spawn()?;
 let start=Instant::now();loop{if let Some(status)=child.try_wait()?{if status.success()&&output.is_file(){return Ok(());}return Err(err("Word conversion failed. Ensure Word is installed, activated, closed, and the source format is supported."));}
 if start.elapsed()>Duration::from_secs(90){let _=child.kill();let _=child.wait();return Err(err("Word conversion timed out. Check for any Word window or prompt; no existing Word process was forcibly closed."));}std::thread::sleep(Duration::from_millis(100));}
}
pub struct Work{pub dir:PathBuf}
impl Work{pub fn new()->io::Result<Self>{let mut nonce=[0u8;16];getrandom::fill(&mut nonce).map_err(|_|err("Random source unavailable"))?;let name=nonce.iter().map(|v|format!("{v:02x}")).collect::<String>();let dir=std::env::temp_dir().join(format!("RustOfficeConvert-{name}"));fs::create_dir(&dir)?;Ok(Self{dir})}}
impl Drop for Work{fn drop(&mut self){for name in ["input.docx","output.docx","output.odt","output.doc","output.pdf"]{let _=fs::remove_file(self.dir.join(name));}let _=fs::remove_dir(&self.dir);}}
pub fn import(path:&Path)->io::Result<crate::docx::Document>{
 if fs::metadata(path)?.len()>100*1024*1024{return Err(err("Conversion input too large"));}let temp=Work::new()?;let output=temp.dir.join("output.docx");convert(path,&output,12)?;crate::docx::read_docx(&output)
}
pub fn export(doc:&crate::docx::Document,format:i32)->io::Result<Vec<u8>>{let temp=Work::new()?;let input=temp.dir.join("input.docx");let output=temp.dir.join(match format{23=>"output.odt",0=>"output.doc",17=>"output.pdf",_=>return Err(err("Unsupported conversion output"))});fs::write(&input,crate::docx::encode_docx(doc)?)?;convert(&input,&output,format)?;if fs::metadata(&output)?.len()>100*1024*1024{return Err(err("Converted file too large"));}fs::read(output)}
#[cfg(test)]#[test]fn optional_word_conversion(){if std::env::var_os("OFFICE_TEST_WORD_CONVERSION").is_none(){return;}let doc=crate::docx::Document::from_text("Conversion fixture, no personal content.");let w=Work::new().unwrap();for (fmt,ext)in[(0,"doc"),(23,"odt"),(17,"pdf")]{let data=export(&doc,fmt).unwrap();let p=w.dir.join(format!("output.{ext}"));fs::write(&p,data).unwrap();let result=import(&p).unwrap();assert!(result.plain().contains("Conversion fixture"));}}
