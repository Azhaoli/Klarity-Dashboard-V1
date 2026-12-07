use actix_web::{
	web,
	HttpResponse,
	Responder,
	http::StatusCode
};

use chrono::Utc;
use handlebars::Handlebars;
use serde_json::json;
use sqlx::{ Row, sqlite };

use crate::utils::*;

// ######## UPDATING SCORE REPORTS ########
#[actix_web::get("/delete_report/{date}")]
pub async fn delete_report(data: web::Data<Appdata>, path: web::Path<String>) -> impl Responder {
	let date = path.into_inner();
	
	let report_row: Option<sqlite::SqliteRow> = sqlx::query("DELETE FROM reports WHERE date=?")
		.bind(date.clone())
		.fetch_optional(&data.db_pool)
		.await
		.unwrap();
	
	println!("[+] Deleting score report for {}", date);
	web::Redirect::to("/view_reports")
}

#[actix_web::get("/new_report")]
pub async fn new_report(data: web::Data<Appdata>, request: web::Query<GetScoreReport>) -> HttpResponse {
	let query = request.into_inner();
	
	let date = Utc::now().date_naive().format("'%Y-%m-%d'").to_string();
	println!("{}", date);
	let pass = query.score >= data.settings.lock().unwrap().threshold;
	
	let report: Option<sqlite::SqliteRow> = sqlx::query(
		"INSERT INTO reports (date, sink_dishes, sink_debris, floor_debris, counter_debris, score, pass) VALUES (?, ?, ?, ?, ?, ?, ?)"
	)		
		.bind(&date)
		.bind(&query.sink_dishes)
		.bind(&query.sink_debris)
		.bind(&query.floor_debris)
		.bind(&query.counter_debris)
		.bind(&query.score)
		.bind(pass)
		.fetch_optional(&data.db_pool)
		.await
		.unwrap();
		
	println!("[+] New score report created for {date}");
	HttpResponse::Ok().into()
}

// ########## DASHBOARD REPORTS PAGE ########
#[actix_web::get("/view_reports")]
pub async fn view_reports_nopath(data: web::Data<Appdata>) -> impl Responder {
	let dates: Vec<sqlite::SqliteRow> = sqlx::query("SELECT date FROM reports")
		.fetch_all(&data.db_pool)
		.await
		.unwrap();
	
	if dates.len() == 0 { return web::Redirect::to("/"); }
	let first_date: String = dates[0].try_get("date").unwrap();
	web::Redirect::to(format!("/view_reports/{}", first_date))
}

#[actix_web::get("/view_reports/{date}")]
pub async fn view_reports(data: web::Data<Appdata>, path: web::Path<String>) -> HttpResponse {
	let date = path.into_inner();
	
	let report_query: Option<sqlite::SqliteRow> = sqlx::query("SELECT * FROM reports WHERE date=?")
		.bind(date.clone())
		.fetch_optional(&data.db_pool)
		.await
		.unwrap();
	
	if report_query.is_none() {
		println!("[-] report {} not found in the database", date);
		return HttpResponse::build(StatusCode::OK).into();
	}
	
	let all_reports: Vec<String> = sqlx::query("SELECT date FROM reports")
		.fetch_all(&data.db_pool)
		.await
		.unwrap()
		.iter()
		.map(|row| row.try_get("date").unwrap_or("___".to_string()))
		.collect();
	
	println!("[+] Loading cleanlines report for {}", date);
	let selected_report = ScoreReport::from_row(report_query.unwrap());
	
	let mut page_data = json!({
		"reports": all_reports,
		"date": selected_report.date,
		"sink_dishes": format!("{:.1}", selected_report.sink_dishes as f32 / 10.0),
		"sink_debris": format!("{:.1}", selected_report.sink_debris as f32 / 10.0),
		"counter_debris": format!("{:.1}", selected_report.counter_debris as f32 / 10.0),
		"floor_debris": format!("{:.1}", selected_report.floor_debris as f32 / 10.0),
		"score": format!("{:.1}", selected_report.score as f32 / 10.0),
		"pass": if selected_report.pass { "PASS" }else { "FAIL" }
	});
	
	let mut handlebars = Handlebars::new();
	handlebars.register_template_string("reports", include_str!("reports.hbs"));
	let rendered_page = handlebars.render("reports", &page_data).unwrap();

	HttpResponse::build(StatusCode::OK)
		.content_type("text/html; charset=utf-8")
		.body(rendered_page)
}

