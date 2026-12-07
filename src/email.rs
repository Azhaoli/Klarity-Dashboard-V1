use lettre::{
	Message,
	SmtpTransport,
	Transport,
	transport::smtp::authentication::Credentials,
	message::header::ContentType
};
use tokio_cron_scheduler::{
	Job,
	JobScheduler,
	JobBuilder,
	JobSchedulerError
};
use sqlx::{ Row, sqlite };
use serde_json::json;
use chrono_tz;
use actix_web::web;
use handlebars::Handlebars;
use uuid::Uuid;
use crate::utils::{ Appdata, User, ScoreReport };

// ######## MANAGING EMAIL NOTIFICATION EVENTS ########
async fn send_email(data: web::Data<Appdata>, email: String) {
	println!("[?] sending email to: {}", &email);
	
	// get most recent cleanliness report
	let report_query: Option<sqlite::SqliteRow> = sqlx::query("SELECT * FROM reports ORDER BY date DESC LIMIT 1")
		.fetch_optional(&data.db_pool)
		.await
		.unwrap_or(None);
		
	let report_data = if report_query.is_none() {
		println!("[-] No cleanliness reports to send");
		return;	
	} else {
		let report = ScoreReport::from_row(report_query.unwrap());
		json!({
			"style": include_str!("./static/style.css"),
			"date": report.date,
			"sink_dishes": format!("{:.1}", report.sink_dishes as f32 / 10.0),
			"sink_debris": format!("{:.1}", report.sink_debris as f32 / 10.0),
			"counter_debris": format!("{:.1}", report.counter_debris as f32 / 10.0),
			"floor_debris": format!("{:.1}", report.floor_debris as f32 / 10.0),
			"score": format!("{:.1}", report.score as f32 / 10.0),
			"pass": if report.pass { "PASS" }else { "FAIL" }
		})
	};
	
	let mut handlebars = Handlebars::new();
	handlebars.register_template_string("email_body", include_str!("email_template.hbs"));
	let rendered_page = handlebars.render("email_body", &report_data).unwrap();
	
	let email_content = Message::builder()
		.from("klaritynotificationsystem@gmail.com".parse().unwrap())
		.to(email.parse().unwrap())
		.subject("Latest Score Report from Klarity")
		.header(ContentType::TEXT_HTML)
		.body(rendered_page)
		.unwrap();
	
	let creds = Credentials::new(
		"klaritynotificationsystem@gmail.com".to_string(),
		"xlkv wizz cgbp rtom".to_string()
	);
	
	let mailer = SmtpTransport::relay("smtp.gmail.com")
		.unwrap()
		.credentials(creds)
		.build();
	
	match mailer.send(&email_content) {
		Ok(_) => { println!("[+] email sent to {:?} sucessfully", email); }
		Err(err) => { println!("[-] unable to send email to {:?} : {:#?}", email, err); }
	}
}

pub async fn schedule_email(data: web::Data<Appdata>, scheduler: web::Data<JobScheduler>, email: String, time: String) -> Result<Uuid, JobSchedulerError> {
    // time format: HH:MM eg. 11:30
    let time_parts: Vec<&str> = time.split(":").collect();

    let cron_expr = &format!("0 {} {} */1 * *", time_parts[1], time_parts[0]);
	let email_copy = email.clone();

	// create new cron job for notification event
    let job = JobBuilder::new()
    	.with_timezone(chrono_tz::America::Denver)
    	.with_cron_job_type()
    	.with_schedule(cron_expr)
    	.unwrap()
    	.with_run_async(Box::new(move |_uuid, _lock| {
        let state = data.clone();
		    let task_label = email_copy.clone();
		    Box::pin({
		    	let task_email = email_copy.clone();
		    	async move { send_email(state, task_email).await; }
		    })
		}))
		.build()
    	.unwrap();
	println!("[+] email for: {} at: {} added to scheduler", &email, &time);

    scheduler.add(job).await
}

// initialize recurring email events on startup (cronjobs are not preserved on server reset)
pub async fn create_email_events(data: web::Data<Appdata>, scheduler: web::Data<JobScheduler>) -> Result<(), JobSchedulerError> {
	let email_rows: Vec<sqlite::SqliteRow> = sqlx::query("SELECT user_id, email, time FROM profiles")
		.fetch_all(&data.db_pool)
		.await
		.unwrap();
		
	if email_rows.len() == 0 {
		println!("[+] no existing profiles to schedule events for");
		return Ok(());
	};

	for email_row in email_rows {
		let user = User::from_row(email_row);		
		let uuid: Uuid = schedule_email(data.clone(), scheduler.clone(), user.email.clone(), user.time.clone()).await?;

		print!("[?] scheduling event for {} at {} ...", user.email, user.time);
		let _: Option<sqlite::SqliteRow> = sqlx::query("UPDATE profiles SET user_id=? WHERE user_id=?")
			.bind(uuid.to_string())
			.bind(user.user_id)
			.fetch_optional(&data.db_pool)
			.await
			.unwrap(); 
		println!("done, cron uuid: {uuid}");
	}
	return Ok(());
}
