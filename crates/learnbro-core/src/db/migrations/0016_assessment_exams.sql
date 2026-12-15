-- 0016: Probearbeiten, die aus den Themen einer Arbeit erzeugt wurden (#140).
-- Die Probearbeit selbst ist ein normales Übungsblatt (exams); hier nur die Zuordnung.
CREATE TABLE assessment_exams (
    assessment_id TEXT NOT NULL REFERENCES assessments(id) ON DELETE CASCADE,
    exam_id       TEXT NOT NULL REFERENCES exams(id) ON DELETE CASCADE,
    PRIMARY KEY (assessment_id, exam_id)
) STRICT;
