-- yoke schema v10. レビューの指摘（DEC-103）を廃止した（DEC-104）。
-- v9 のまま起動したデータがあるので 009 は残し、ここで表を外す（更新前のバックアップには残る）。
DROP TABLE IF EXISTS review_comments;
