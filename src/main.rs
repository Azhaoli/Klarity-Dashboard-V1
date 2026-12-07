mod reports;
mod utils;
mod email;
mod users;

use crate::reports::{
	delete_report,
	new_report,
	view_reports,
	view_reports_nopath
};

use crate::utils::{
	GlobalSettings,
	Appdata,
};

use crate::users::{
	new_user,
	create_user,
	update_user,
	delete_user,
	contact_info,
	contact_info_nopath
};

use crate::email::create_email_events;

use actix_web::{
	get,
	web,
	App,
	HttpServer,
	HttpResponse,
	Responder,
	http::StatusCode
};
use openssl::ssl::{
	SslAcceptor,
	SslFiletype,
	SslMethod
};

use std::{
	time::Duration,
	process,
	process::Command,
	sync::Mutex
};

use serde_json::json;
use sqlx::{ Row, sqlite };
use actix_files::Files;
use handlebars::Handlebars;
use tokio_cron_scheduler::JobScheduler;

// ######## DASHBOARD SETTINGS PAGE ########
#[actix_web::get("/update_settings")]
async fn update_settings(data: web::Data<Appdata>, query: web::Query<GlobalSettings>) -> impl Responder {
	let settings = query.into_inner();
	*data.settings.lock().unwrap() = GlobalSettings::new(settings.threshold, settings.time, settings.delay);
	println!("[+] Global settings updated");
	
	web::Redirect::to("/view_settings")
}

#[actix_web::get("/view_settings")]
async fn view_settings(data: web::Data<Appdata>) -> HttpResponse {
	let settings_lock = data.settings.lock().unwrap();

	let mut page_data = json!({
		"threshold": settings_lock.threshold,
		"time": settings_lock.time,
		"delay": settings_lock.delay
	});
	let mut handlebars = Handlebars::new();
	handlebars.register_template_string("settings", include_str!("settings.hbs"));
	let rendered_page = handlebars.render("settings", &page_data).unwrap();

	HttpResponse::build(StatusCode::OK)
		.content_type("text/html; charset=utf-8")
		.body(rendered_page)
}

// ######## DASHBOARD HOME PAGE ########
#[actix_web::get("/")]
async fn welcome() -> HttpResponse {
	let page_data = json!({});
	let mut handlebars = Handlebars::new();
	handlebars.register_template_string("home", include_str!("home.hbs"));
	let rendered_page = handlebars.render("home", &page_data).unwrap();

	HttpResponse::build(StatusCode::OK)
		.content_type("text/html; charset=utf-8")
		.body(rendered_page)
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
	// ######## Get host ip address ########
	print!("[?] Getting host ip address...");
	let output = Command::new("hostname").args(&["-I"])
    	.output()
    	.expect("failed to run system command")
    	.stdout;
   
    let addresses = String::from_utf8(output).unwrap();
    let IP_ADDR = addresses
    	.trim()
    	.split(" ")
    	.collect::<Vec<&str>>()[0];
	println!("done");
	
	let PORT = 8080;
	
	// ######## Establish database connection ########
	print!("[?] Establishing connection to database...");
	let db_options = sqlite::SqliteConnectOptions::new()
		.filename("AppData.db")
		.create_if_missing(false);
		
	let db_pool = sqlite::SqlitePool::connect_with(db_options)
		.await
		.unwrap_or_else(|e| {
			println!("failed: {e}");
			process::exit(1);
		});

	println!("done");
	
	// ######## Create and initialize tokio cron job scheduler ########
	print!("[?] Initializing job scheduler...");
	let scheduler = JobScheduler::new()
		.await
		.expect("failed to create scheduler");
	
	scheduler.start().await.expect("failed to start scheduler");
	println!("done");

	let config = web::Data::new(Appdata{ db_pool, settings: Mutex::new(GlobalSettings::default()) });
	let runtime = web::Data::new(scheduler.clone());
	
	create_email_events(config.clone(), runtime.clone()).await;
	
	// ######## Load and apply ssl/ tls certificates ########
	print!("[?] Loading SSL keychain...");
	let mut certificate = SslAcceptor::mozilla_intermediate(SslMethod::tls())?;
	certificate.set_private_key_file("key.pem", SslFiletype::PEM)?;
	certificate.set_certificate_chain_file("cert.pem")?;
	println!("done");
	
	println!("[+] server running on port {IP_ADDR}:{PORT}");
	
	// ######## Initialize web server ########
	HttpServer::new(move || {
		App::new()
			.app_data(config.clone())
			.app_data(runtime.clone())
			.service(welcome)
			
			.service(contact_info)
			.service(contact_info_nopath)
			.service(delete_user)
			.service(update_user)
			.service(new_user)
			.service(create_user)
			
			.service(view_reports)
			.service(view_reports_nopath)
			.service(new_report)
			.service(delete_report)
			
			.service(view_settings)
			.service(update_settings)

			.service(Files::new("/static/favicon", ".").index_file("./static/favicon.ico"))
			.service(Files::new("/static/style", ".").index_file("./static/style.css"))
	})
		.bind_openssl(format!("{IP_ADDR}:{PORT}"), certificate)?
		.client_disconnect_timeout(Duration::from_secs(0))
		.workers(2)
		.run()
		.await	
}
