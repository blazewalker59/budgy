CREATE TABLE `device_tokens` (
	`id` text PRIMARY KEY NOT NULL,
	`member_id` text NOT NULL,
	`name` text NOT NULL,
	`token_hash` text NOT NULL,
	`created_at` text NOT NULL,
	`last_used_at` text NOT NULL,
	`revoked_at` text,
	FOREIGN KEY (`member_id`) REFERENCES `user`(`id`) ON UPDATE no action ON DELETE cascade
);
--> statement-breakpoint
CREATE UNIQUE INDEX `device_tokens_token_hash_unique` ON `device_tokens` (`token_hash`);--> statement-breakpoint
CREATE INDEX `device_tokens_member_idx` ON `device_tokens` (`member_id`);--> statement-breakpoint
CREATE TABLE `household_revs` (
	`household_id` text PRIMARY KEY NOT NULL,
	`rev` integer DEFAULT 0 NOT NULL,
	FOREIGN KEY (`household_id`) REFERENCES `households`(`id`) ON UPDATE no action ON DELETE cascade
);
--> statement-breakpoint
-- Each Household's change number starts at 0, and a new one gets its own.
INSERT INTO `household_revs` (`household_id`) SELECT `id` FROM `households`;
--> statement-breakpoint
CREATE TRIGGER `household_revs_start`
AFTER INSERT ON `households`
BEGIN
  INSERT INTO `household_revs` (`household_id`) VALUES (NEW.`id`);
END;
--> statement-breakpoint
-- Every write to the Ledger counts, whoever makes it: the web, a phone, an
-- Agent, a Shortcut or a bank sync (docs/adr/0017).
CREATE TRIGGER `households_rev`
AFTER UPDATE OF `name`, `time_zone`, `owners` ON `households`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = NEW.`id`;
END;
--> statement-breakpoint
CREATE TRIGGER `categories_rev_insert`
AFTER INSERT ON `categories`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = NEW.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `categories_rev_update`
AFTER UPDATE ON `categories`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = NEW.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `categories_rev_delete`
AFTER DELETE ON `categories`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = OLD.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `accounts_rev_insert`
AFTER INSERT ON `accounts`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = NEW.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `accounts_rev_update`
AFTER UPDATE ON `accounts`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = NEW.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `accounts_rev_delete`
AFTER DELETE ON `accounts`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = OLD.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `account_labels_rev_insert`
AFTER INSERT ON `account_labels`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = NEW.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `account_labels_rev_update`
AFTER UPDATE ON `account_labels`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = NEW.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `account_labels_rev_delete`
AFTER DELETE ON `account_labels`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = OLD.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `balances_rev_insert`
AFTER INSERT ON `balances`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = NEW.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `balances_rev_update`
AFTER UPDATE ON `balances`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = NEW.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `balances_rev_delete`
AFTER DELETE ON `balances`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = OLD.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `transactions_rev_insert`
AFTER INSERT ON `transactions`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = NEW.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `transactions_rev_update`
AFTER UPDATE ON `transactions`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = NEW.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `transactions_rev_delete`
AFTER DELETE ON `transactions`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = OLD.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `store_rules_rev_insert`
AFTER INSERT ON `store_rules`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = NEW.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `store_rules_rev_update`
AFTER UPDATE ON `store_rules`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = NEW.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `store_rules_rev_delete`
AFTER DELETE ON `store_rules`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = OLD.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `budget_targets_rev_insert`
AFTER INSERT ON `budget_targets`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = NEW.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `budget_targets_rev_update`
AFTER UPDATE ON `budget_targets`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = NEW.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `budget_targets_rev_delete`
AFTER DELETE ON `budget_targets`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = OLD.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `planned_expenses_rev_insert`
AFTER INSERT ON `planned_expenses`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = NEW.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `planned_expenses_rev_update`
AFTER UPDATE ON `planned_expenses`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = NEW.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `planned_expenses_rev_delete`
AFTER DELETE ON `planned_expenses`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = OLD.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `pay_schedules_rev_insert`
AFTER INSERT ON `pay_schedules`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = NEW.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `pay_schedules_rev_update`
AFTER UPDATE ON `pay_schedules`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = NEW.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `pay_schedules_rev_delete`
AFTER DELETE ON `pay_schedules`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = OLD.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `saved_lenses_rev_insert`
AFTER INSERT ON `saved_lenses`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = NEW.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `saved_lenses_rev_update`
AFTER UPDATE ON `saved_lenses`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = NEW.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `saved_lenses_rev_delete`
AFTER DELETE ON `saved_lenses`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = OLD.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `settings_rev_insert`
AFTER INSERT ON `settings`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = NEW.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `settings_rev_update`
AFTER UPDATE ON `settings`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = NEW.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `settings_rev_delete`
AFTER DELETE ON `settings`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = OLD.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `money_in_rev_insert`
AFTER INSERT ON `money_in`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = NEW.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `money_in_rev_update`
AFTER UPDATE ON `money_in`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = NEW.`household_id`;
END;
--> statement-breakpoint
CREATE TRIGGER `money_in_rev_delete`
AFTER DELETE ON `money_in`
BEGIN
  UPDATE `household_revs` SET `rev` = `rev` + 1 WHERE `household_id` = OLD.`household_id`;
END;
