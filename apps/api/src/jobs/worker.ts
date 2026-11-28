import { getSupabaseAdmin } from "../lib/supabase.js";

export async function enqueueAnalysisJob(analysisId: string): Promise<void> {
  const { error } = await getSupabaseAdmin().from("analysis_jobs").insert({
    analysis_id: analysisId,
  });
  if (error) {
    throw error;
  }
}
