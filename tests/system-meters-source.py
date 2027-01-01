# SPDX-License-Identifier: GPL-3.0-only
"""Extract the actual widget renderer with synthetic WIT host types.

Usage: python tests/system-meters-source.py widgets/system-meters/src/lib.rs /tmp/system-meters-tests.rs
Then: rustc --edition 2024 --test -O -Awarnings /tmp/system-meters-tests.rs -o /tmp/system-meters-tests
No host API, native desktop or device is accessed.
"""
import pathlib,sys
src=pathlib.Path(sys.argv[1]).read_text()
start=src.index('wit_bindgen::generate!')
end=src.index('});',start)+3
src=src[:start]+src[end:]
src=src.replace('export!(SystemMeters);','')
preamble='''
#[derive(Clone,Debug,PartialEq)] struct Node {kind:NodeKind,children:Vec<u32>}
#[derive(Clone,Debug,PartialEq)] enum NodeKind {Text(String),Caption(String),Progress(f32),Icon(String),Row,Column,Spacer,Meter(Meter)}
#[derive(Clone,Debug,PartialEq)] struct Meter {style:MeterStyle,value:f32,label:String}
#[derive(Clone,Debug,PartialEq)] enum MeterStyle {Core,Dots,Gauge,Ring}
#[derive(Clone)] struct Battery {percent:u8,plugged_in:bool}
#[derive(Clone,Debug)] struct ProcessUsage {name:String,cpu:f32,memory:u64}
struct Meters {cpu:Option<f32>,memory_total:u64,memory_used:u64,received:Option<f64>,sent:Option<f64>,battery:Option<Battery>}
struct Response;struct Answer;
trait Guest {fn render(widget:String)->Vec<Node>;fn activate(widget:String,action:String);fn fetched(request:u32,outcome:Result<Response,String>);fn settings_changed();fn answer(query:String)->Vec<Answer>;fn run_answer(id:String);fn shortcut(id:String);}
thread_local! {static DATA:std::cell::RefCell<Vec<ProcessUsage>>=const{std::cell::RefCell::new(Vec::new())};static CALLS:std::cell::Cell<usize>=const{std::cell::Cell::new(0)};static FAIL:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
fn now()->u64{12*3600}
fn system_processes()->Result<Vec<ProcessUsage>,String>{Ok(DATA.with(|d|std::mem::take(&mut *d.borrow_mut())))}
fn system_meters()->Result<Meters,String>{CALLS.with(|c|c.set(c.get()+1));if FAIL.with(|f|f.get()){Err("unavailable".into())}else{Ok(Meters{cpu:Some(0.5),memory_total:1,memory_used:1,received:None,sent:None,battery:None})}}
fn sample(n:usize)->Vec<ProcessUsage>{(0..n).map(|i|ProcessUsage{name:format!("p{i}"),cpu:((i*197+3)%127) as f32/127.,memory:((i*17)%31) as u64}).collect()}
fn set(data:Vec<ProcessUsage>){DATA.with(|d|*d.borrow_mut()=data);}
fn names(nodes:&[Node])->Vec<String>{nodes.iter().filter_map(|n|match &n.kind{NodeKind::Text(s) if s.starts_with('p')=>Some(s.clone()),_=>None}).collect()}
#[test] fn independent_sources_survive_meter_failure(){FAIL.with(|f|f.set(true));set(sample(12));let result=SystemMeters::render("system.top-cpu".into());assert_eq!(names(&result).len(),3);assert_eq!(CALLS.with(|c|c.get()),0);set(sample(12));assert_eq!(names(&SystemMeters::render("system.top-ram".into())).len(),3);assert_eq!(CALLS.with(|c|c.get()),0);assert!(SystemMeters::render("system.day-progress".into()).iter().any(|n|n.kind==NodeKind::Caption("12:00".into())));assert_eq!(CALLS.with(|c|c.get()),0);}
#[test] fn process_order_matches_stable_sort(){for n in [0,1,2,3,4,128,4096]{for cpu in [false,true]{let mut data=sample(n);if n>=4{data[1].cpu=f32::NAN;data[2].cpu=f32::INFINITY;data[3].cpu=f32::NAN;}let mut expected=data.clone();if cpu{expected.sort_by(|a,b|b.cpu.total_cmp(&a.cpu));}else{expected.sort_by_key(|p|std::cmp::Reverse(p.memory));}set(data);let actual=SystemMeters::render(if cpu{"top-cpu"}else{"top-ram"}.into());assert_eq!(names(&actual),expected.into_iter().take(3).map(|p|p.name).collect::<Vec<_>>());}}}
#[test] fn cpu_meter_still_reads_meters(){assert!(SystemMeters::render("cpu".into()).iter().any(|n|n.kind==NodeKind::Caption("50%".into())));assert_eq!(CALLS.with(|c|c.get()),1);}
'''
pathlib.Path(sys.argv[2]).write_text(src+'\n'+preamble)
