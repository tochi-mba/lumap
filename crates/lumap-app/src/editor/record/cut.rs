//! The beat cut's place in the app: finding the show's takes, making a cut on its thread and
//! telling the panel how it goes.

use super::montage::{self, Montage};
use crate::editor::panels::steps::record_cut::CutAsk;
use crate::editor::LumapApp;

impl LumapApp {
    /// The takes browser's part of a frame: what the panel asked for, and how the cut being
    /// made is coming along.
    pub(crate) fn tick_cut(&mut self) {
        match self.panels.cut.ask.take() {
            Some(CutAsk::Scan) => self.scan_takes(),
            Some(CutAsk::Make) => self.make_cut(),
            Some(CutAsk::Cancel) => {
                if let Some(job) = &self.montage {
                    job.cancel();
                    self.editor.status = "Cancelling the beat cut.".into();
                }
            }
            None => {}
        }
        let Some(job) = &self.montage else {
            return;
        };
        let progress = job.progress();
        let over = job.over();
        self.panels.cut.progress = Some(progress.clone());
        if over {
            self.editor.status = progress.text();
            self.montage = None;
            // The cut is listed with its take now.
            self.scan_takes();
        }
    }

    /// Lists the takes of this show in the recording folders.
    fn scan_takes(&mut self) {
        let folders = self.record_plan().folders;
        let takes = montage::takes_of(&folders, &self.editor.project.name);
        self.panels.cut.set_takes(takes);
    }

    /// Starts making the planned cut, unless something stands in the way.
    fn make_cut(&mut self) {
        if self.montage.is_some() {
            return;
        }
        if self.on_air() {
            self.editor.status = "The beat cut waits until the show and its recording end.".into();
            return;
        }
        let plan = match self.panels.cut.plan.clone() {
            Some(Ok(plan)) => plan,
            Some(Err(why)) => {
                self.editor.status = why.text().into();
                return;
            }
            None => return,
        };
        match Montage::start(self.record.encoders(), plan) {
            Ok(job) => {
                self.editor.status = "Making the beat cut.".into();
                self.panels.cut.progress = Some(job.progress());
                self.montage = Some(job);
            }
            Err(e) => {
                self.editor.status = format!("lumap could not start the beat cut ({e}).");
            }
        }
    }
}
