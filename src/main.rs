#![windows_subsystem = "windows"]
mod model;
mod flow_layout;
mod font_map;
mod text_object;
mod secure;
mod conversion;
mod share;
mod odt;
mod docx;
mod shapes;
mod box_text;
#[allow(dead_code)]mod text_store;
#[allow(dead_code)]mod text_lines;
#[allow(dead_code)]mod text_heads;
mod text_pages;
#[allow(dead_code)]mod text_paint;
#[allow(dead_code)]mod text_control;mod text_access;
mod objects;
mod equation;
mod charts;
mod object_xml;
mod package;
mod pptx;
mod pptx_design;
mod templates;
mod number;
mod calc;
mod calc_fn;
mod calc_run;
mod calc_stat;
mod book;
mod book_ops;
mod pivot;
mod sheet_view;
mod xlsx;
mod xlsx_write;
mod pdf_draw;
mod pdf_edit;
mod pdf_export;
mod pdf_sign;
mod pdf_text;
mod media;
mod pdf;
mod pdf_notes;
mod pdf_page;
mod pdf_view;
mod ui;
fn main() { ui::run(); }




