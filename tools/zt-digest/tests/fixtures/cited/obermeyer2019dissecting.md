<!-- PDF page 1 -->

# UC Berkeley

# 加州大学伯克利分校

## UC Berkeley Previously Published Works

## 加州大学伯克利分校已发表作品

## Title

## 标题

Dissecting racial bias in an algorithm used to manage the health of populations

剖析用于管理人群健康的算法中的种族偏见

## Permalink

## 永久链接

<https://escholarship.org/uc/item/6h92v832>

## Journal

## 期刊

Science, 366(6464)

## ISSN

0036-8075

## Authors

## 作者

Obermeyer, Ziad

Powers, Brian

Vogeli, Christine

et al.

等

## Publication Date

## 发表日期

2019-10-25

## DOI

10.1126/science.aax2342

Peer reviewed

同行评审

<!-- PDF page 2 -->

## RESEARCH ARTICLE

## 研究论文

## ECONOMICS

## 经济学

## Dissecting racial bias in an algorithm used to manage the health of populations

## 剖析用于管理人群健康的算法中的种族偏见

Ziad Obermeyer$^{1,2*}$, Brian Powers$^{3}$, Christine Vogeli$^{4}$, Sendhil Mullainathan$^{5*†}$

Health systems rely on commercial prediction algorithms to identify and help patients with complex health needs. We show that a widely used algorithm, typical of this industry-wide approach and affecting millions of patients, exhibits significant racial bias: At a given risk score, Black patients are considerably sicker than White patients, as evidenced by signs of uncontrolled illnesses. Remedying this disparity would increase the percentage of Black patients receiving additional help from 17.7 to 46.5%. The bias arises because the algorithm predicts health care costs rather than illness, but unequal access to care means that we spend less money caring for Black patients than for White patients. Thus, despite health care cost appearing to be an effective proxy for health by some measures of predictive accuracy, large racial biases arise. We suggest that the choice of convenient, seemingly effective proxies for ground truth can be an important source of algorithmic bias in many contexts.

卫生系统依赖商业预测算法来识别并帮助具有复杂健康需求的患者。我们表明，一种广泛使用的、代表了整个行业通行做法并影响数百万患者的算法存在显著的种族偏见：在给定的风险评分下，黑人患者明显比白人患者病得更重，这体现在未受控疾病的各项体征上。消除这一差距将使接受额外帮助的黑人患者比例从17.7%提高到46.5%。该偏见产生的原因在于算法预测的是医疗成本而非疾病本身，但医疗可及性的不平等意味着我们在照顾黑人患者上花费的资金少于白人患者。因此，尽管从某些预测准确性指标来看，医疗成本似乎是健康状况的有效代理变量，但仍会产生严重的种族偏见。我们指出，在许多情境下，为真实状况选择方便且看似有效的代理变量可能是算法偏见的重要来源。

There is growing concern that algorithms may reproduce racial and gender disparities via the people building them or through the data used to train them (1–3). Empirical work is increasingly lending support to these concerns. For example, job search ads for highly paid positions are less likely to be presented to women (4), searches for distinctively Black-sounding names are more likely to trigger ads for arrest records (5), and image searches for professions such as CEO produce fewer images of women (6). Facial recognition systems increasingly used in law enforcement perform worse on recognizing faces of women and Black individuals (7, 8), and natural language processing algorithms encode language in gendered ways (9).

人们日益担忧，算法可能通过其构建者或用于训练它们的数据复制种族和性别差距（1–3）。实证研究正越来越多地支持这些担忧。例如，高薪职位的求职广告不太可能向女性展示（4），搜索具有明显黑人特征的名字更有可能触发逮捕记录广告（5），而对首席执行官等职业的图像搜索产生的女性图像较少（6）。日益用于执法的人脸识别系统在识别女性和黑人面孔时表现较差（7, 8），自然语言处理算法则以带性别偏向的方式对语言进行编码（9）。

Empirical investigations of algorithmic bias, though, have been hindered by a key constraint: Algorithms deployed on large scales are typically proprietary, making it difficult for independent researchers to dissect them. Instead, researchers must work “from the outside,” often with great ingenuity, and resort to clever work-arounds such as audit studies. Such efforts can document disparities, but understanding how and why they arise—much less figuring out what to do about them—is difficult without greater access to the algorithms themselves. Our understanding of a mechanism therefore typically relies on theory or exercises with

然而，对算法偏见的实证调查一直受到一个关键制约：大规模部署的算法通常是专有且不公开的，这使得独立研究者难以对其加以剖析。相反，研究者往往只能依靠极大的独创性“从外部”开展工作，并借助审计研究等巧妙的变通方法。这类努力可以记录差距，但如果没有更多接触算法本身的机会，就很难理解这些差距是如何以及为何产生的——更不用说找出应对之策。因此，我们对机制的理解通常依赖于理论或借助

researcher-created algorithms (10–13). Without an algorithm's training data, objective function, and prediction methodology, we can only guess as to the actual mechanisms for the important algorithmic disparities that arise.

研究者自建算法的练习（10–13）。如果无法获知算法的训练数据、目标函数和预测方法，我们就只能对实际出现的重要算法差距背后的真实机制进行猜测。

In this study, we exploit a rich dataset that provides insight into a live, scaled algorithm deployed nationwide today. It is one of the largest and most typical examples of a class of commercial risk-prediction tools that, by industry estimates, are applied to roughly 200 million people in the United States each year. Large health systems and payers rely on this algorithm to target patients for “high-risk care management” programs. These programs seek to improve the care of patients with complex health needs by providing additional resources, including greater attention from trained providers, to help ensure that care is well coordinated. Most health systems use these programs as the cornerstone of population health management efforts, and they are widely considered effective at improving outcomes and satisfaction while reducing costs (14–17). Because the programs are themselves expensive—with costs going toward teams of dedicated nurses, extra primary care appointment slots, and other scarce resources—health systems rely extensively on algorithms to identify patients who will benefit the most (18, 19).

在本研究中，我们利用一个丰富的数据集，得以深入观察当今在全国范围内实时、大规模部署的一种算法。它是商业风险预测工具类别中规模最大、最具代表性的例子之一；据行业估计，这类工具每年应用于美国约2亿人。大型卫生系统和支付方依赖这一算法来为“高风险护理管理”项目锁定目标患者。这些项目旨在通过提供额外资源——包括受训医疗人员更多的关注——来帮助确保护理协调有序，从而改善具有复杂健康需求患者的护理。大多数卫生系统将这些项目用作人群健康管理工作的基石，并普遍认为它们在改善健康结果和满意度同时降低成本方面行之有效（14–17）。由于项目本身费用高昂——成本用于组建专职护士团队、增设初级保健预约名额以及其他稀缺资源——卫生系统高度依赖算法来识别获益最大的患者（18, 19）。

Identifying patients who will derive the greatest benefit from these programs is a challenging causal inference problem that requires estimation of individual treatment effects. To solve this problem, health systems make a key assumption: Those with the greatest care needs will benefit the most from the program. Under this assumption, the targeting problem becomes a pure prediction policy problem (20). Developers then build algorithms

识别将从这些项目中获得最大益处的患者是一个极具挑战性的因果推断问题，需要估计个体处理效应。为解决这一问题，卫生系统作出了一个关键假设：护理需求最大的患者将从项目中获益最多。在这一假设下，目标锁定问题就转化为一个纯粹的预测政策问题（20）。随后，开发者构建算法，

that rely on past data to build a predictor of future health care needs.

利用历史数据来构建未来医疗需求的预测模型。

Our dataset describes one such typical algorithm. It contains both the algorithm's predictions as well as the data needed to understand its inner workings: that is, the underlying ingredients used to form the algorithm (data, objective function, etc.) and links to a rich set of outcome data. Because we have the inputs, outputs, and eventual outcomes, our data allow us a rare opportunity to quantify racial disparities in algorithms and isolate the mechanisms by which they arise. It should be emphasized that this algorithm is not unique. Rather, it is emblematic of a generalized approach to risk prediction in the health sector, widely adopted by a range of for- and non-profit medical centers and governmental agencies (21).

我们的数据集描述了这样一个典型的算法。它既包含算法的预测结果，也包含理解其内部运行机制所需的数据：即构成算法的基础要素（数据、目标函数等），并与丰富的结果数据相链接。由于我们同时掌握了输入、输出和最终结果，这些数据为我们提供了一个难得的机会来量化算法中的种族差距，并分离出这些差距产生的机制。应当强调的是，这一算法并非特例。相反，它代表了卫生部门风险预测的一种普遍方法，被众多营利性和非营利性医疗中心以及政府机构广泛采用（21）。

Our analysis has implications beyond what we learn about this particular algorithm. First, the specific problem solved by this algorithm has analogies in many other sectors: The predicted risk of some future outcome (in our case, health care needs) is widely used to target policy interventions under the assumption that the treatment effect is monotonic in that risk, and the methods used to build the algorithm are standard. Mechanisms of bias uncovered in this study likely operate elsewhere. Second, even beyond our particular finding, we hope that this exercise illustrates the importance, and the large opportunity, of studying algorithmic bias in health care, not just as a model system but also in its own right. By any standard—e.g., number of lives affected, life-and-death consequences of the decision—health is one of the most important and widespread social sectors in which algorithms are already used at scale today, unbeknownst to many.

我们的分析所具有的启示超出了我们对这一特定算法的认识。首先，该算法所解决的具体问题在许多其他领域都有类似情形：在假设处理效应相对于风险单调递增的前提下，人们广泛使用对某种未来结果（在我们的案例中为医疗需求）的预测风险来定向实施政策干预，而且构建算法所用的方法也是标准方法。本研究揭示的偏见机制很可能在其他地方同样存在。其次，甚至超越我们的具体发现本身，我们希望这一研究能够说明在医疗保健领域研究算法偏见的重要性和巨大机遇——不仅将其作为一个模型系统，而且将其作为本身极具价值的课题。无论从哪个标准来看——例如受影响的人数、决策对生死的后果——医疗保健都是当今在许多人不知情的情况下已经大规模使用算法的最重要、最广泛的社会部门之一。

## Data and analytic strategy

## 数据与分析策略

Working with a large academic hospital, we identified all primary care patients enrolled in risk-based contracts from 2013 to 2015. Our primary interest was in studying differences between White and Black patients. We formed race categories by using hospital records, which are based on patient self-reporting. Any patient who identified as Black was considered to be Black for the purpose of this analysis. Of the remaining patients, those who self-identified as races other than White (e.g., Hispanic) were so considered (data on these patients are presented in table S1 and fig. S1 in the supplementary materials). We considered all remaining patients to be White. This approach allowed us to study one particular racial difference of social and historical interest between patients who self-identified as Black and patients who self-identified as White without another race or ethnicity; it has the disadvantage of not allowing for the study of intersectional racial

我们与一家大型学术医院合作，识别了2013年至2015年间参加风险共担合同的所有初级保健患者。我们的主要兴趣在于研究白人与黑人患者之间的差异。我们根据基于患者自我报告的医院记录来划分种族类别。任何自我认定为黑人的患者在本分析中均被视为黑人。在其余患者中，自我认定为白人以外其他种族（如西班牙裔）的患者被归为相应类别（这些患者的数据见补充材料中的表S1和图S1）。我们将所有其余患者视为白人。这种方法使我们能够研究具有社会和历史意义的特定种族差异，即自我认定为黑人的患者与自我认定为白人且无其他种族或族裔身份的患者之间的差异；其缺点是不允许研究交叉性种族

$^{1}$ School of Public Health, University of California, Berkeley, Berkeley, CA, USA.  $^{2}$ Department of Emergency Medicine, Brigham and Women's Hospital, Boston, MA, USA.  $^{3}$ Department of Medicine, Brigham and Women's Hospital, Boston, MA, USA.  $^{4}$ Morgan Institute Health Policy Center, Massachusetts General Hospital, Boston, MA, USA.  $^{5}$ Booth School of Business, University of Chicago, Chicago, IL, USA. \*These authors contributed equally to this work.

$^{1}$ 加州大学伯克利分校公共卫生学院，美国加利福尼亚州伯克利。 $^{2}$ 布莱根妇女医院急诊医学科，美国马萨诸塞州波士顿。 $^{3}$ 布莱根妇女医院内科，美国马萨诸塞州波士顿。 $^{4}$ 麻省总医院摩根研究所卫生政策中心，美国马萨诸塞州波士顿。 $^{5}$ 芝加哥大学布斯商学院，美国伊利诺伊州芝加哥。\*这些作者对本工作贡献同等。

†Corresponding author. Email: <sendhil.mullainathan@chicagobooth.edu>

†通讯作者。电子邮箱：<sendhil.mullainathan@chicagobooth.edu>

<!-- PDF page 3 -->

and ethnic identities. Our main sample thus consisted of (i) 6079 patients who self-identified as Black and (ii) 43,539 patients who self-identified as White without another race or ethnicity, whom we observed over 11,929 and 88,080 patient-years, respectively (1 patient-year represents data collected for an individual patient in a calendar year). The sample was 71.2% enrolled in commercial insurance and 28.8% in Medicare; on average, 50.9 years old; and 63% female (Table 1).

和族裔身份。因此，我们的主要样本包括：（i）6079名自我认定为黑人的患者，以及（ii）43,539名自我认定为白人且无其他种族或族裔身份的患者，我们对他们分别观察了11,929和88,080个人年（1个人年代表在一个日历年内为单个患者收集的数据）。样本中71.2%参加商业保险，28.8%参加联邦医疗保险（Medicare）；平均年龄50.9岁；63%为女性（表1）。

For these patients, we obtained algorithmic risk scores generated for each patient-year. In the health system we studied, risk scores are generated for each patient during the enrollment period for the system's care management program. Patients above the 97th percentile are automatically identified for enrollment in the program. Those above the 55th percentile are referred to their primary care physician, who is provided with contextual data about the patients and asked to consider whether they would benefit from program enrollment.

对于这些患者，我们获得了每个患者年生成的算法风险评分。在我们研究的卫生系统中，风险评分是在该系统护理管理项目的参保期内为每位患者生成的。高于第97百分位的患者会被自动识别以纳入该项目。高于第55百分位的患者则会被转介给其初级保健医生，医生会收到关于患者的背景数据，并被要求考虑他们是否会从参加项目中受益。

Many existing metrics of algorithmic bias may apply to this scenario. Some definitions focus on calibration \[i.e., whether the realized value of some variable of interest Y matches the risk score R (2, 22, 23)]; others on statistical parity of some decision D influenced by the algorithm (10); and still others on balance of average predictions, conditional on the realized outcome (22). Given this multiplicity and the growing recognition that not all conditions can be simultaneously satisfied (3, 10, 22), we focus on metrics most relevant to the real-world use of the algorithm, which are related to calibration bias \[formally, comparing Blacks B and Whites W,  $E[Y|R, W] = E[Y|R, B]$  indicates the absence of bias (here, E is the expectation operator)]. The algorithm's stated goal is to predict complex health needs for the purpose of targeting an intervention that manages those needs. Thus, we compare the algorithmic risk score for patient i in year t ( $R_{i,t}$ ), formed on the basis of claims data  $X_{i,t-1}$  from the prior year, to data on patients' realized health  $H_{i,t}$ , assessing how well the algorithmic risk score is calibrated across race for health outcomes  $H_{i,t}$ . We also ask how well the algorithm is calibrated for costs  $C_{i,t}$ .

许多现有的算法偏见指标都可能适用于这一情景。一些定义侧重于校准［即某个感兴趣变量Y的实现值是否与风险评分R相匹配（2, 22, 23）］；另一些侧重于受算法影响的某项决策D的统计均等（10）；还有一些侧重于在给定实现结果的条件下平均预测值的平衡（22）。鉴于这种多样性，以及人们日益认识到并非所有条件都能同时满足（3, 10, 22），我们关注与算法实际使用最相关的指标，即与校准偏见相关的指标［形式化地说，比较黑人B和白人W， $E[Y|R, W] = E[Y|R, B]$ 表明不存在偏见（此处E为期望算子）］。该算法的既定目标是预测复杂的健康需求，以便针对性地实施管理这些需求的干预措施。因此，我们将患者i在t年的算法风险评分（ $R_{i,t}$ ，基于前一年的索赔数据 $X_{i,t-1}$ 形成）与患者实现的健康数据 $H_{i,t}$ 进行比较，评估算法风险评分在健康结果 $H_{i,t}$ 上的跨种族校准情况。我们还考察了该算法在成本 $C_{i,t}$ 上的校准情况。

To measure H, we link predictions to a wide range of outcomes in electronic health record data, including all diagnoses (in the form of International Classification of Diseases codes) as well as key quantitative laboratory studies and vital signs capturing the severity of chronic illnesses. To measure C, we link predictions to insurance claims data on utilization, including outpatient and emergency visits, hospitalizations, and health care costs. These data, and the rationale for the specific measures of H used in this study, are described in more detail in the supplementary materials.

为了衡量H，我们将预测结果与电子健康记录数据中的广泛结果相链接，包括所有诊断（以《国际疾病分类》编码形式呈现）以及反映慢性病严重程度的关键定量实验室检查和生命体征。为了衡量C，我们将预测结果与有关医疗利用率的保险索赔数据相链接，包括门诊和急诊就诊、住院治疗以及医疗成本。这些数据以及本研究中使用特定H指标的理由，在补充材料中有更详细的说明。

## Health disparities conditional on risk score

## 给定风险评分下的健康差距

We begin by calculating an overall measure of health status, the number of active chronic conditions \[or “comorbidity score,” a metric used extensively in medical research (24) to provide a comprehensive view of a patient's health (25)] by race, conditional on algorithmic risk score. Fig. 1A shows that, at the same level of algorithm-predicted risk, Blacks have significantly more illness burden than Whites. We can quantify these differences by choosing one point on the x axis that corresponds to a very-high-risk group (e.g., patients at the 97th percentile of risk score, at which patients are auto-identified for program enrollment), where Blacks have 26.3% more chronic illnesses than Whites (4.8 versus 3.8 distinct conditions; P < 0.001).

我们首先按种族计算健康状况的总体衡量指标——活跃慢性病数量［或称“共病评分”，这是医学研究中广泛使用的指标（24），用于提供患者健康的全面视图（25）］，并控制算法风险评分。图1A显示，在算法预测风险水平相同的情况下，黑人的疾病负担显著高于白人。我们可以通过在横轴上选择一个对应于极高风险群体的点（例如位于风险评分第97百分位的患者，在该点患者会被自动识别以纳入项目）来量化这些差异：在此处，黑人的慢性病数量比白人多26.3%（4.8种对3.8种不同疾病；P < 0.001）。

What do these prediction differences mean for patients? Algorithm scores are a key input to decisions about future enrollment in a care coordination program. So as we might expect, with less-healthy Blacks scored at similar risk scores to more-healthy Whites, we find evidence

这些预测差异对患者意味着什么？算法评分是决定未来是否纳入护理协调项目的关键输入。因此，正如我们所料，由于健康状况较差的黑人获得的评分与更健康的白人相近，我们发现了

Table 1. Descriptive statistics on our sample, by race. BP, blood pressure; LDL, low-density lipoprotein.

表1. 按种族划分的样本描述性统计。BP，血压；LDL，低密度脂蛋白。

<table><tr><td></td><td>White</td><td>Black</td></tr><tr><td>n (patient-years)</td><td>88,080</td><td>11,929</td></tr><tr><td>n (patients)</td><td>43,539</td><td>6079</td></tr><tr><td colspan="3">Demographics</td></tr><tr><td>Age</td><td>51.3</td><td>48.6</td></tr><tr><td>Female (%)</td><td>62</td><td>69</td></tr><tr><td colspan="3">Care management program</td></tr><tr><td>Algorithm score (percentile)</td><td>50</td><td>52</td></tr><tr><td>Race composition of program (%)</td><td>81.8</td><td>18.2</td></tr><tr><td colspan="3">Care utilization</td></tr><tr><td>Actual cost</td><td>$7540</td><td>$8442</td></tr><tr><td>Hospitalizations</td><td>0.09</td><td>0.13</td></tr><tr><td>Hospital days</td><td>0.50</td><td>0.78</td></tr><tr><td>Emergency visits</td><td>0.19</td><td>0.35</td></tr><tr><td>Outpatient visits</td><td>4.94</td><td>4.31</td></tr><tr><td colspan="3">Mean biomarker values</td></tr><tr><td>HbA1c (%)</td><td>5.9</td><td>6.4</td></tr><tr><td>Systolic BP (mmHg)</td><td>126.6</td><td>130.3</td></tr><tr><td>Diastolic BP (mmHg)</td><td>75.5</td><td>75.7</td></tr><tr><td>Creatinine (mg/dl)</td><td>0.89</td><td>0.98</td></tr><tr><td>Hematocrit (%)</td><td>40.7</td><td>37.8</td></tr><tr><td>LDL (mg/dl)</td><td>103.4</td><td>103.0</td></tr><tr><td colspan="3">Active chronic illnesses (comorbidities)</td></tr><tr><td>Total number of active illnesses</td><td>1.20</td><td>1.90</td></tr><tr><td>Hypertension</td><td>0.29</td><td>0.44</td></tr><tr><td>Diabetes, uncomplicated</td><td>0.08</td><td>0.22</td></tr><tr><td>Arrythmia</td><td>0.09</td><td>0.08</td></tr><tr><td>Hypothyroid</td><td>0.09</td><td>0.05</td></tr><tr><td>Obesity</td><td>0.07</td><td>0.18</td></tr><tr><td>Pulmonary disease</td><td>0.07</td><td>0.11</td></tr><tr><td>Cancer</td><td>0.07</td><td>0.06</td></tr><tr><td>Depression</td><td>0.06</td><td>0.08</td></tr><tr><td>Anemia</td><td>0.05</td><td>0.10</td></tr><tr><td>Arthritis</td><td>0.04</td><td>0.04</td></tr><tr><td>Renal failure</td><td>0.03</td><td>0.07</td></tr><tr><td>Electrolyte disorder</td><td>0.03</td><td>0.05</td></tr><tr><td>Heart failure</td><td>0.03</td><td>0.05</td></tr><tr><td>Psychosis</td><td>0.03</td><td>0.05</td></tr><tr><td>Valvular disease</td><td>0.03</td><td>0.02</td></tr><tr><td>Stroke</td><td>0.02</td><td>0.03</td></tr><tr><td>Peripheral vascular disease</td><td>0.02</td><td>0.02</td></tr><tr><td>Diabetes, complicated</td><td>0.02</td><td>0.07</td></tr><tr><td>Heart attack</td><td>0.01</td><td>0.02</td></tr><tr><td>Liver disease</td><td>0.01</td><td>0.02</td></tr></table>

<!-- PDF page 4 -->

![Figure on PDF page 4](../Assets/Obermeyer_et_al_2019_Dissecting_Racial_Bias_Algorithm_Science/images/4586e79fef97c4dd330fe5a300230fd1.png)

Fig. 1. Number of chronic illnesses versus algorithm-predicted risk, by race. (A) Mean number of chronic conditions by race, plotted against algorithm risk score. (B) Fraction of Black patients at or above a given risk score for the original algorithm (“original”) and for a simulated scenario that removes algorithmic bias (“simulated”: at each threshold of risk, defined at a given percentile on the x axis, healthier Whites above the threshold are

图1. 按种族划分的慢性病数量与算法预测风险。（A）按种族划分的平均慢性病数量与算法风险评分的关系。（B）原始算法（“original”）和消除算法偏见的模拟情景（“simulated”：在横轴给定百分位定义的每个风险阈值处，阈值以上较健康的白人会被

![Figure on PDF page 4](../Assets/Obermeyer_et_al_2019_Dissecting_Racial_Bias_Algorithm_Science/images/ec7e25d6a1b6438b19c8e1ede40d6477.png)

replaced with less healthy Blacks below the threshold, until the marginal patient is equally healthy). The × symbols show risk percentiles by race; circles show risk deciles with 95% confidence intervals clustered by patient. The dashed vertical lines show the auto-identification threshold (the black line, which denotes the 97th percentile) and the screening threshold (the gray line, which denotes the 55th percentile).

阈值以下较不健康的黑人替换，直到边际患者同样健康）中，达到或超过给定风险评分的黑人患者比例。×符号表示按种族划分的风险百分位；圆圈表示按患者聚类的带95%置信区间的风险十分位。虚线垂直线表示自动识别阈值（黑线，表示第97百分位）和筛查阈值（灰线，表示第55百分位）。

of substantial disparities in program screening. We quantify this by simulating a counterfactual world with no gap in health conditional on risk. Specifically, at some risk threshold  $\alpha$ , we identify the supramarginal White patient (i) with  $R_{i} > \alpha$  and compare this patient's health to that of the inframarginal Black patient (j) with  $R_{j} < \alpha$ . If  $H_{i} > H_{j}$ , as measured by number of chronic medical conditions, we replace the (healthier, but supramarginal) White patient with the (sicker, but inframarginal) Black patient. We repeat this procedure until  $H_{i} = H_{j}$ , to simulate an algorithm with no predictive gap between Blacks and Whites. Fig. 1B shows the results: At all risk thresholds  $\alpha$  above the 50th percentile, this procedure would increase the fraction of Black patients. For example, at  $\alpha = 97$ th percentile, among those auto-identified for the program, the fraction of Black patients would rise from 17.7 to 46.5%.

项目筛查中存在显著差距的证据。我们通过模拟一个在给定风险下健康状况没有差距的反事实世界来量化这一点。具体而言，在某个风险阈值 $\alpha$ 处，我们识别出满足 $R_{i} > \alpha$ 的超边际白人患者（i），并将该患者的健康状况与满足 $R_{j} < \alpha$ 的次边际黑人患者（j）进行比较。如果以慢性病数量衡量的 $H_{i} > H_{j}$ ，我们就用（病得更重但处于次边际的）黑人患者替换（更健康但处于超边际的）白人患者。我们重复这一过程直到 $H_{i} = H_{j}$ ，以模拟一个在黑人和白人之间没有预测差距的算法。图1B展示了结果：在第50百分位以上的所有风险阈值 $\alpha$ 处，这一过程都会提高黑人患者的比例。例如，在 $\alpha = 97$ 百分位处，在被自动识别纳入项目的患者中，黑人患者的比例将从17.7%上升到46.5%。

We then turn to a more multidimensional picture of the complexity and severity of patients' health status, as measured by biomarkers that index the severity of the most common chronic illnesses in our sample (as shown in Table 1). This allows us to identify patients who might derive a great deal of benefit from care management programs—e.g., patients with severe diabetes who are at risk of catastrophic complications if they do not lower their blood sugar (18, 26). (The materials and methods section describes several experiments to rule out a large effect of the program on these health measures in year t; had there been such an effect, we could not easily use the measures to assess the accuracy of the algorithm's predictions on health, because the program is allocated as a function of algorithm score.) Across all of these important markers of health needs—severity of diabetes, high blood pressure, renal failure, cholesterol, and anemia—we find that Blacks are substantially less healthy than Whites at any level of algorithm predictions, as shown in Fig. 2. Blacks have more-severe hypertension, diabetes, renal failure, and anemia, and higher cholesterol. The magnitudes of these differences are large: For example, differences in severity of hypertension (systolic pressure: 5.7 mmHg) and diabetes \[glycated hemoglobin (HbA1c): 0.6%] imply differences in all-cause mortality of 7.6% (27) and 30% (28), respectively, calculated using data from clinical trials and longitudinal studies.

随后，我们转向更全面地描绘患者健康状况的复杂性和严重程度，使用能够反映样本中最常见慢性病严重程度的生物标志物加以衡量（如表1所示）。这使我们能够识别可能从护理管理项目中获益匪浅的患者——例如，如果不降低血糖就面临灾难性并发症风险的重症糖尿病患者（18, 26）。（材料与方法部分描述了几项实验，以排除项目在t年对这些健康指标产生重大影响的可能性；如果存在这种影响，我们就无法轻易使用这些指标来评估算法对健康预测的准确性，因为项目是作为算法评分的函数进行分配的。）在所有这些重要的健康需求指标上——糖尿病、高血压、肾衰竭、胆固醇和贫血的严重程度——我们都发现，在任何算法预测水平下，黑人的健康状况都明显差于白人，如图2所示。黑人患有更严重的高血压、糖尿病、肾衰竭和贫血，且胆固醇更高。这些差异的幅度很大：例如，高血压严重程度（收缩压：5.7 mmHg）和糖尿病［糖化血红蛋白（HbA1c）：0.6%］的差异，根据临床试验和纵向研究的数据计算，分别意味着全因死亡率存在7.6%（27）和30%（28）的差异。

## Mechanism of bias

## 偏见机制

An unusual aspect of our dataset is that we observe the algorithm's inputs and outputs as well as its objective function, providing us a unique window into the mechanisms by which bias arises. In our setting, the algorithm takes in a large set of raw insurance claims data  $X_{i,t-1}$  (features) over the year t - 1: demographics (e.g., age, sex), insurance type, diagnosis and procedure codes, medications, and detailed costs. Notably, the algorithm specifically excludes race.

我们数据集的一个不寻常之处在于，我们既能观察到算法的输入和输出，也能观察到其目标函数，这为我们理解偏见产生的机制提供了一个独特的窗口。在我们的研究背景中，算法输入的是第t-1年内大量原始保险索赔数据 $X_{i,t-1}$ （特征）：人口统计学信息（如年龄、性别）、保险类型、诊断和手术编码、药物以及详细成本。值得注意的是，该算法明确排除了种族变量。

The algorithm uses these data to predict  $Y_{i,t}$  (i.e., the label). In this instance, the algorithm takes total medical expenditures (for simplicity, we denote “costs”  $C_{t}$ ) in year t as the label. Thus, the algorithm’s prediction on health needs is, in fact, a prediction on health costs.

算法利用这些数据来预测 $Y_{i,t}$ （即标签）。在此案例中，算法将第t年的总医疗支出（为简便起见，我们将“成本”记为 $C_{t}$ ）作为标签。因此，算法对健康需求的预测实际上是对医疗成本的预测。

As a first check on this potential mechanism of bias, we calculate the distribution of realized costs C versus predicted costs R. By this metric, one could call the algorithm unbiased. Fig. 3A shows that, at every level of algorithm-predicted risk, Blacks and Whites have (roughly) the same costs the following year. In other words, the algorithm's predictions are well calibrated across races. For example, at the median risk score, Black patients had costs of \$5147 versus \$4995 for Whites (U.S. dollars); in the top 5% of algorithm-predicted risk, costs were \$35,541 for Blacks versus \$34,059 for Whites.

作为对这一潜在偏见机制的初步检验，我们计算了实现成本C相对于预测成本R的分布。按照这一指标，人们可能会称该算法是无偏的。图3A显示，在算法预测风险的每一个水平上，黑人和白人在次年的成本（大致）相同。换言之，算法的预测在不同种族之间校准良好。例如，在风险评分中位数处，黑人患者的成本为5147美元，而白人患者为4995美元；在算法预测风险最高的前5%群体中，黑人患者的成本为35,541美元，而白人患者为34,059美元。

<!-- PDF page 5 -->

Because these programs are used to target patients with high costs, these results are largely inconsistent with algorithmic bias, as measured by calibration: Conditional on risk score, predictions do not favor Whites or Blacks anywhere in the risk distribution.

由于这些项目用于锁定高成本患者，从校准角度衡量的结果在很大程度上与算法偏见并不相符：在给定风险评分的条件下，预测结果在风险分布的任何位置都不会偏向白人或黑人。

To summarize, we find substantial disparities in health conditional on risk but little disparity in costs. On the one hand, this is surprising: Health care costs and health needs are highly correlated, as sicker patients need and receive more care, on average. On the other hand, there are many opportunities for a wedge to creep in between needing health care and receiving health care—and crucially, we find that wedge to be correlated with race, as shown in Fig. 3B. At a given level of health (again measured by number of chronic illnesses), Blacks generate lower costs than Whites—on average, \$1801 less per year, holding constant the number of chronic illnesses (or \$1144 less, if we instead hold constant the specific individual illnesses that contribute to the sum). Table S2 also shows that Black patients generate very different kinds of costs: for example, fewer inpatient surgical and outpatient specialist costs, and more costs related to emergency visits and dialysis. These results suggest that the driving force behind the bias we detect is that Black patients generate lesser medical expenses, conditional on health, even when we account for specific comorbidities. As a result, accurate prediction of costs necessarily means being racially biased on health.

总而言之，我们发现在给定风险下健康状况存在显著差距，但成本几乎没有差距。一方面，这令人惊讶：医疗成本与健康需求高度相关，因为平均而言病得更重的患者需要并接受更多护理。另一方面，在需要医疗保健与接受医疗保健之间存在许多可能产生楔子的机会——关键在于，我们发现这一楔子与种族相关，如图3B所示。在给定的健康水平下（同样以慢性病数量衡量），黑人产生的成本低于白人——在保持慢性病数量不变的情况下，平均每年少1801美元（或者，如果我们改为保持构成总数的具体单项疾病不变，则少1144美元）。表S2还显示，黑人患者产生的成本类型截然不同：例如，住院手术和门诊专科成本较少，而与急诊就诊和透析相关的成本更多。这些结果表明，我们检测到的偏见背后的驱动力在于：即使我们考虑了特定的共病，在给定健康状况下，黑人患者产生的医疗支出仍然更低。因此，准确预测成本必然意味着在健康状况上存在种族偏见。

How might these disparities in cost arise? The literature broadly suggests two main potential channels. First, poor patients face substantial barriers to accessing health care, even when enrolled in insurance plans. Although the population we study is entirely insured, there are many other mechanisms by which poverty can lead to disparities in use of health care: geography and differential access to transportation, competing demands from jobs or child care, or knowledge of reasons to seek care (29–31). To the extent that race and socioeconomic status are correlated, these factors will differentially affect Black patients. Second, race could affect costs directly via several channels: direct (“taste-based”) discrimination, changes to the doctor-patient relationship, or others. A recent trial randomly assigned Black patients to a Black or White primary care provider and found significantly higher uptake of recommended preventive care when the provider was Black (32). This is perhaps the most rigorous demonstration of this effect, and it fits with a larger literature on potential mechanisms by which race can affect health care directly. For example, it has long been documented that Black patients have reduced trust in the health care system (33), a fact that some studies trace to the revelations of the Tuskegee study and other adverse experiences (34). A substantial literature in psychology has documented physicians' differential perceptions of Black patients, in terms of intelligence, affiliation (35), or pain tolerance (36). Thus, whether it is communication, trust, or bias, something about the interactions of Black patients with the health care system itself leads to reduced use of health care. The collective effect of these many channels is to lower health spending substantially for Black

这些成本差距是如何产生的？文献大致提出了两个主要潜在渠道。首先，贫困患者即使参加了保险计划，在获得医疗保健方面也面临巨大障碍。尽管我们研究的人群全部投保，但贫困仍可能通过许多其他机制导致医疗利用率的差距：地理位置和交通便利性差异、工作或育儿方面的竞争性需求，或者缺乏就医原因的相关知识（29–31）。在种族与社会经济地位相关的程度上，这些因素将对黑人患者产生差异化影响。其次，种族可能通过多种渠道直接影响成本：直接的（“基于偏好的”）歧视、医患关系的变化或其他因素。最近一项随机对照试验将黑人患者随机分配给黑人或白人初级保健提供者，发现当提供者为黑人时，推荐预防性护理的接受率显著更高（32）。这可能是对该效应最严谨的证明，并且与关于种族可能直接影响医疗保健的潜在机制的更广泛文献相一致。例如，长期以来有文献记录黑人患者对卫生系统的信任度较低（33），一些研究将这一事实追溯至塔斯基吉研究（Tuskegee study）的曝光及其他不良经历（34）。大量心理学文献记录了医生对黑人患者在智力、亲和力（35）或疼痛耐受力（36）方面的差异化认知。因此，无论是沟通、信任还是偏见，黑人患者与卫生系统本身的互动方式在某种程度上导致了医疗利用率的降低。这诸多渠道的共同作用是在给定需求的条件下大幅降低了对黑人的医疗支出——

patients, conditional on need—a finding that has been appreciated for at least two decades (37).

这一发现至少在二十年来一直受到重视（37）。

## Problem formulation

## 问题表述

Our findings highlight the importance of the choice of the label on which the algorithm is trained. On the one hand, the algorithm manufacturer's choice to predict future costs is reasonable: The program's goal, at least in part, is

我们的发现凸显了选择训练算法所用标签的重要性。一方面，算法制造商选择预测未来成本是合理的：该项目的目标至少部分在于

![Figure on PDF page 5](../Assets/Obermeyer_et_al_2019_Dissecting_Racial_Bias_Algorithm_Science/images/565366747fb10fb70e5e82f330e876b1.png)

![Figure on PDF page 5](../Assets/Obermeyer_et_al_2019_Dissecting_Racial_Bias_Algorithm_Science/images/67777910689f64af7648f4c84c5061ea.png)

![Figure on PDF page 5](../Assets/Obermeyer_et_al_2019_Dissecting_Racial_Bias_Algorithm_Science/images/f70c1e1527b9914a0156df32a7701d61.png)

![Figure on PDF page 5](../Assets/Obermeyer_et_al_2019_Dissecting_Racial_Bias_Algorithm_Science/images/88422ef6fb5552b09b0bc388c7773e78.png)

![Figure on PDF page 5](../Assets/Obermeyer_et_al_2019_Dissecting_Racial_Bias_Algorithm_Science/images/aaa3f23cfd448cf561443eec981d19b0.png)

Fig. 2. Biomarkers of health versus algorithm-predicted risk, by race. (A to

图2. 按种族划分的健康生物标志物与算法预测风险。（A至

E) Racial differences in a range of biological measures of disease severity, conditional on algorithm risk score, for the most common diseases in the population studied. The × symbols show risk percentiles by race, except in (C) where they show risk ventiles; circles show risk quintiles with 95% confidence intervals clustered by patient. The y axis in (D) has been trimmed for readability, so the highest percentiles of values for Black patients are not shown. The dashed vertical lines show the auto-identification threshold (black line: 97th percentile) and the screening threshold (gray line: 55th percentile).

E）在研究人群最常见疾病中，控制算法风险评分后一系列疾病严重程度生物指标的种族差异。×符号表示按种族划分的风险百分位，但在（C）中表示风险二十分位；圆圈表示按患者聚类的带95%置信区间的风险五分位。（D）中的纵轴为了可读性进行了裁剪，因此未显示黑人患者的最高百分位值。虚线垂直线表示自动识别阈值（黑线：第97百分位）和筛查阈值（灰线：第55百分位）。

E Anemia severity: hematocrit

E 贫血严重程度：血细胞比容

![Figure on PDF page 5](../Assets/Obermeyer_et_al_2019_Dissecting_Racial_Bias_Algorithm_Science/images/d8f7c8348bf40807d53b04fe6fdadd98.png)

<!-- PDF page 6 -->

to reduce costs, and it stands to reason that patients with the greatest future costs could have the greatest benefit from the program. As noted in the supplementary materials, the manufacturer is not alone. Although the details of individual algorithms vary, the cost label reflects the industry-wide approach. For example, the Society of Actuaries's comprehensive evaluation of the 10 most widely used algorithms, including the particular algorithm we study, used cost prediction as its accuracy metric (21). As noted in the report, the enthusiasm for cost prediction is not restricted to industry: Similar algorithms are developed and used by non-profit hospitals, academic groups, and governmental agencies, and are often described in academic literature on targeting population health interventions (18, 19).

降低成本，而且理所当然地，未来成本最高的患者可能从项目中获益最多。正如补充材料所指出的，这家制造商并非孤例。尽管各个算法的细节有所不同，但成本标签反映了整个行业的通行做法。例如，精算师协会对包括我们所研究的特定算法在内的10种最广泛使用的算法进行的全面评估，就将成本预测作为其准确性指标（21）。正如该报告所指出的，对成本预测的热衷不仅限于行业：非营利性医院、学术团体和政府机构也开发并使用类似的算法，这些算法在关于人群健康干预目标锁定的学术文献中也经常被提及（18, 19）。

On the other hand, future cost is by no means the only reasonable choice. For example, the evidence on care management programs shows that they do not operate to reduce costs globally. Rather, these programs primarily work to prevent acute health decompensations that lead to catastrophic health care utilization (indeed, they actually work to increase other categories of costs, such as primary care and home health assistance; see table S2). Thus avoidable future costs, i.e., those related to emergency visits and hospi- talizations, could be a useful label to predict. Alternatively, rather than predicting costs at all, we could simply predict a measure of health; e.g., the number of active chronic health conditions. Because the program ultimately operates to improve the management of these conditions, patients with the most encounters related to them could also be a promising group on which to deploy preventative interventions.

另一方面，未来成本绝非唯一合理的选择。例如，有关护理管理项目的证据表明，它们并非旨在全局性地降低成本。相反，这些项目主要致力于预防导致灾难性医疗利用的急性健康失代偿（事实上，它们实际上会增加其他类别的成本，如初级保健和家庭健康辅助；见表S2）。因此，可避免的未来成本，即与急诊就诊和住院治疗相关的成本，可能是一个值得预测的有用标签。或者，与其完全预测成本，我们不如直接预测一项健康指标；例如，活跃慢性健康状况的数量。由于该项目最终旨在改善对这些疾病的管理，因此与此类疾病相关就诊次数最多的患者也可能是部署预防性干预措施的一个有前景的群体。

The dilemma of which label to choose relates to a growing literature on “problem formulation” in data science: the task of turning an often amorphous concept we wish to predict into a concrete variable that can be predicted in a given dataset (38). Problems in health seem particularly challenging: Health is, by nature, holistic and multidimensional, and there is no single, precise way to measure it. Health care costs, though well measured and readily available in insurance claims data, are also the result of a complex aggregation process with a number of distortions due to structural inequality, incentives, and inefficiency. So although the choice of label is perhaps the single most important decision made in the development of a prediction algorithm, in our setting and in many others, there is often a confusingly large array of different options, each with its own profile of costs and benefits.

选择哪个标签的困境与数据科学中关于“问题表述”的日益增多的文献有关：即将我们希望预测的一个通常模糊不清的概念转化为可在给定数据集中进行预测的具体变量的任务（38）。健康领域的问题似乎尤为棘手：健康在本质上是整体性的和多维度的，没有单一、精确的衡量方法。医疗成本虽然在保险索赔数据中测量良好且易于获取，但也是由于结构性不平等、激励机制和低效率导致的诸多扭曲所产生的复杂加总过程的结果。因此，尽管标签选择或许是预测算法开发过程中最重要的单一决策，但在我们的情境及许多其他情境下，往往存在着令人眼花缭乱的多种不同选项，每种选项都有其自身的成本和收益特征。

## Experiments on label choice

## 标签选择实验

Through a series of experiments with our data-set, we can gain some insight into how label choice affects both predictive performance and racial bias. We develop three new predictive algorithms, all trained in the same way, to predict the following outcomes: total cost in year t (this tailors cost predictions to our own dataset rather than the national training set), avoidable cost in year t (due to emergency visits and hospitalizations), and health in year t (measured by the number of chronic conditions that flare up in that year). We train all models in a random  $\frac{2}{3}$  training set and show all results only from the  $\frac{1}{3}$  holdout set. Furthermore, as with the original algorithm, we exclude race from the feature set (more details are in the materials and methods).

通过在我们的数据集上开展一系列实验，我们可以深入了解标签选择如何同时影响预测性能和种族偏见。我们开发了三种新的预测算法，均以相同方式训练，以预测以下结果：t年的总成本（这使成本预测契合我们自己的数据集而非全国训练集）、t年的可避免成本（由急诊就诊和住院引起）以及t年的健康状况（以当年发作的慢性病数量衡量）。我们在随机的 $\frac{2}{3}$ 训练集上训练所有模型，并仅展示 $\frac{1}{3}$ 留出集上的结果。此外，与原始算法一样，我们将种族排除在特征集之外（更多细节见材料与方法）。

Table 2 shows the results of these experiments. The first finding is that all algorithms perform reasonably well for predicting not only the outcome on which they were trained but also the other outcomes: The concentration of realized outcomes in those at or above the 97th percentile is notably similar for all algorithms across all outcomes. The largest difference in performance across algorithms is seen for cost prediction: Of all costs in the holdout set, the fraction generated by those at or above the 97th percentile is $16.5\%$ for the cost predictor versus $12.1\%$ for the predictor

表2展示了这些实验的结果。第一个发现是，所有算法不仅在预测其所训练的结果方面表现相当不错，在预测其他结果方面也是如此：在预测风险达到或超过第97百分位的群体中，所有算法在所有结果上的实现结果集中度都极为相似。算法之间最大的性能差异出现在成本预测上：在留出集的所有成本中，预测风险达到或超过第97百分位的人所产生的比例，成本预测器为 $16.5\%$ ，而慢性病预测器为 $12.1\%$ 。

A

![Figure on PDF page 6](../Assets/Obermeyer_et_al_2019_Dissecting_Racial_Bias_Algorithm_Science/images/c0dd2dd80295b414c7dd3d6331731c3a.png)

B

![Figure on PDF page 6](../Assets/Obermeyer_et_al_2019_Dissecting_Racial_Bias_Algorithm_Science/images/4655d3e20846856636dd3475e2aa505a.png)

Fig. 3. Costs versus algorithm-predicted risk, and costs versus health, by race. (A) Total medical expenditures by race, conditional on algorithm risk score. The dashed vertical lines show the auto-identification threshold (black line: 97th percentile) and the screening threshold (gray line: 55th percentile). (B) Total medical expenditures by race, conditional on number of chronic conditions. The × symbols show risk percentiles; circles show risk deciles with 95% confidence intervals clustered by patient. The y axis uses a log scale.

图3. 按种族划分的成本与算法预测风险，以及成本与健康状况。（A）控制算法风险评分后的按种族划分的总医疗支出。虚线垂直线表示自动识别阈值（黑线：第97百分位）和筛查阈值（灰线：第55百分位）。（B）控制慢性病数量后的按种族划分的总医疗支出。×符号表示风险百分位；圆圈表示按患者聚类的带95%置信区间的风险十分位。纵轴使用对数刻度。

<!-- PDF page 7 -->

of chronic conditions. We then test for label choice bias, defined analogously to calibration bias above: For two algorithms trained to predict Y and  $Y'$ , and using a threshold  $\tau$  indexing a (similarly sized) high-risk group, we would test  $p[B|R > \tau] = p[B|R' > \tau]$  (here, p denotes probability and B represents Black patients).

随后，我们检验了标签选择偏见，其定义与上述校准偏见类似：对于训练用于预测Y和 $Y'$ 的两个算法，使用标定（规模相近的）高风险群体的阈值 $\tau$ ，我们检验 $p[B|R > \tau] = p[B|R' > \tau]$ （此处p表示概率，B代表黑人患者）。

We find that the racial composition of this highest-risk group varies far more across algorithms: The fraction of Black patients at or above these risk levels ranges from 14.1% for the cost predictor to 26.7% for the predictor of chronic conditions. Thus, although there could be many reasonable choices of label—all predictions are highly correlated, and any could be justified as a measure of patients' likely benefit from the program—they have markedly different implications in terms of bias, with nearly twofold variation in composition of Black patients in the highest-risk groups.

我们发现，这一最高风险群体的种族构成在不同算法间的差异要大得多：达到或超过这些风险水平的黑人患者比例，从成本预测器的14.1%到慢性病预测器的26.7%不等。因此，尽管可能有许多合理的标签选择——所有预测都高度相关，而且任何一个都可以被证明是衡量患者可能从项目中获益的合理指标——但在偏见方面，它们却有着截然不同的影响，最高风险群体中黑人患者的构成相差近两倍。

## Relation to human judgment

## 与人类判断的关系

As noted above, the algorithm is not used for program enrollment decisions in isolation. Rather, it is used as a screening tool, in part to alert primary care doctors to high-risk patients. Specifically, for patients at or above a certain level of predicted risk (the 55th percentile), doctors are presented with contextual information from patients' electronic health records and insurance claims and are prompted to consider enrolling them in the program. Thus, realized enrollment decisions largely reflect how doctors respond to algorithmic predictions, along with other administrative factors related to eligibility (for instance, primary care practice site, residence outside of a nursing home, and continual enrollment in an insurance plan).

如上所述，该算法并非孤立地用于项目参保决策。相反，它被用作一种筛查工具，部分目的是提醒初级保健医生关注高风险患者。具体而言，对于预测风险达到或超过特定水平（第55百分位）的患者，医生会收到来自患者电子健康记录和保险索赔的背景信息，并被提示考虑将其纳入项目。因此，实现的参保决策在很大程度上反映了医生如何响应算法预测，以及与资格相关的其他行政因素（例如初级保健执业地点、居住在养老院之外以及持续参加保险计划）。

Table 3 shows statistics on those enrolled in the program, accounting for 1.3% of observations in our sample: The enrolled individuals are 19.2% Black (versus 11.9% Black in our entire sample) and account for 2.9% of all costs and 3.3% of all active chronic conditions in the population as a whole. We then perform four counterfactual simulations to put these numbers in context; naturally, these simulations use only observable factors, not the many unobserved administrative and human factors that also affect enrollment. First, we calculate the realized program enrollment rate within each percentile of the original algorithm's pre-

表3展示了项目参保者的统计数据，占我们样本观察值的1.3%：参保个体中有19.2%为黑人（相比之下，我们整个样本中有11.9%为黑人），并占整个人群所有成本的2.9%和所有活跃慢性病的3.3%。随后，我们进行了四项反事实模拟以将这些数字置于背景之中；自然地，这些模拟仅使用了可观测因素，而未包含同样影响参保的许多不可观测的行政和人为因素。首先，我们计算了原始算法预

dicted risk bins and randomly sample patients in each bin for enrollment. This simulation, which mimics “race-blind” enrollment conditional on algorithm score, would yield an enrolled population that is 18.3% Black (versus 19.2% observed; P = 0.8348). Second, rather than randomly sampling, we sample those with the highest predicted number of active chronic conditions within a risk bin (using our experimental algorithm described above); this would yield a population that is 26.9% Black. Finally, we compare this to simply assigning those with the highest predicted costs, or the highest number of active chronic conditions, to the program (also using our own algorithms detailed above), which would yield 17.2 and 29.2% Black patients, respectively. Thus, although doctors do redress a small part of the algorithm’s bias, they do so far less than an algorithm trained on a different label.

测风险分箱内每个百分位的实际项目参保率，并在每个分箱内随机抽样患者进行参保。这一模拟模仿了在给定算法评分条件下的“种族盲”参保，结果将产生一个黑人占比18.3%的参保群体（观测值为19.2%；P = 0.8348）。其次，我们不进行随机抽样，而是在风险分箱内抽取预测活跃慢性病数量最高的患者（使用我们上述的实验算法）；这将产生一个黑人占比26.9%的群体。最后，我们将此与简单地将预测成本最高或活跃慢性病数量最高的患者分配进项目（同样使用我们上述的算法）进行比较，这分别会产生17.2%和29.2%的黑人患者。因此，尽管医生确实纠正了算法偏见的一小部分，但他们纠正的幅度远小于基于不同标签训练的算法。

## Discussion

## 讨论

Bias attributable to label choice—the difference between some unobserved optimal prediction and the prediction of an algorithm trained on an observed label—is a useful framework through which to understand bias in algorithms, both

可归因于标签选择的偏见——即某些不可观测的最优预测与基于观测标签训练的算法预测之间的差异——是一个有用的框架，有助于理解无论是在卫生部门还是更广泛领域中的

Table 2. Performance of predictors trained on alternative labels. For each new algorithm, we show the label on which it was trained (rows) and the concentration of a given outcome of interest (columns) at or above the 97th percentile of predicted risk. We also show the fraction of Black patients in each group.

表2. 基于替代标签训练的预测器性能。对于每个新算法，我们展示其所训练的标签（行），以及感兴趣的结果（列）在预测风险达到或超过第97百分位处的集中度。我们还展示了每个群体中黑人患者的比例。

<table><tr><td rowspan="2">Algorithm training label</td><td colspan="6">Concentration in highest-risk patients (SE)</td><td rowspan="2" colspan="2">Fraction of Black patients in group with highest risk (SE)</td></tr><tr><td colspan="2">Total costs</td><td colspan="2">Avoidable costs</td><td colspan="2">Active chronic conditions</td></tr><tr><td>Total costs</td><td>0.165</td><td>(0.003)</td><td>0.187</td><td>(0.003)</td><td>0.105</td><td>(0.002)</td><td>0.141</td><td>(0.003)</td></tr><tr><td>Avoidable costs</td><td>0.142</td><td>(0.003)</td><td>0.215</td><td>(0.003)</td><td>0.130</td><td>(0.003)</td><td>0.210</td><td>(0.003)</td></tr><tr><td>Active chronic conditions</td><td>0.121</td><td>(0.003)</td><td>0.182</td><td>(0.003)</td><td>0.148</td><td>(0.003)</td><td>0.267</td><td>(0.003)</td></tr><tr><td>Best-to-worst difference</td><td>0.044</td><td></td><td>0.033</td><td></td><td>0.043</td><td></td><td>0.126</td><td></td></tr></table>

Table 3. Doctors' decisions versus algorithmic predictions. For those enrolled in the high-risk care management program (1.3% of our sample), we first show the fraction of the population that is Black, as well as the fraction of all costs and chronic conditions accounted for by these observations. We also show these quantities for four alternative program enrollment rules, which we simulate in our dataset (using the holdout set when we use our experimental predictors). We first calculate the program

表3. 医生的决策与算法预测。对于参加高风险护理管理项目的患者（占样本的1.3%），我们首先展示该群体中黑人所占的比例，以及这些观察值占所有成本和慢性病的比例。我们还针对四种替代项目参保规则展示了这些数值，这些规则是在我们的数据集中模拟的（在使用实验预测器时采用留出集）。我们首先计算原始算法

enrollment rate within each percentile bin of predicted risk from the original algorithm and either (i) randomly sample patients or (ii) sample those with the highest predicted number of active chronic conditions within a bin and assign them to the program. The resultant values are then compared with values obtained by simply assigning the aforementioned 1.3% of our sample with (iii) the highest predicted cost or (iv) the highest number of active chronic conditions to the program.

预测风险的每个百分位分箱内的项目参保率，然后（i）随机抽样患者或（ii）在分箱内抽取预测活跃慢性病数量最高的患者，并将其分配至项目。随后将所得数值与简单地将样本中上述1.3%的（iii）预测成本最高或（iv）活跃慢性病数量最高的患者分配至项目所获得的数值进行比较。

<table><tr><td>Population</td><td colspan="2">Fraction Black (SE)</td><td colspan="2">Fraction of all costs (SE)</td><td colspan="2">Fraction of all active chronic conditions (SE)</td></tr><tr><td>Observed program enrollment (1.3%)</td><td>0.192</td><td>(0.003)</td><td>0.029</td><td>(0.001)</td><td>0.033</td><td>(0.001)</td></tr><tr><td colspan="7">Simulated alternative enrollment rules</td></tr><tr><td>Random, in predicted-cost bin</td><td>0.183</td><td>(0.003)</td><td>0.044</td><td>(0.002)</td><td>0.034</td><td>(0.001)</td></tr><tr><td>Predicted health, in predicted-cost bin</td><td>0.269</td><td>(0.003)</td><td>0.044</td><td>(0.002)</td><td>0.064</td><td>(0.002)</td></tr><tr><td>Highest predicted cost</td><td>0.172</td><td>(0.003)</td><td>0.100</td><td>(0.002)</td><td>0.047</td><td>(0.002)</td></tr><tr><td>Worst predicted health</td><td>0.292</td><td>(0.004)</td><td>0.067</td><td>(0.002)</td><td>0.076</td><td>(0.002)</td></tr></table>

<!-- PDF page 8 -->

in the health sector and further afield. This is because labels are often measured with errors that reflect structural inequalities (39). Within the health sector, using mortality or readmission rates to measure hospital performance penalizes those serving poor or non-White populations (40, 41). Outside of the health arena, credit-scoring algorithms predict outcomes related to income, thus incorporating disparities in employment and salary (2). Policing algorithms predict measured crime, which also reflects increased scrutiny of some groups (42). Hiring algorithms predict employment decisions or supervisory ratings, which are affected by race and gender biases (43). Even retail algorithms, which set pricing for goods at the national level, penalize poorer households, which are subjected to increased prices as a result (44).

算法偏见。这是因为标签在测量时往往伴随着反映结构性不平等的误差（39）。在卫生部门内，使用死亡率或再入院率来衡量医院绩效会惩罚服务于贫困或非白人群体的医院（40, 41）。在卫生领域之外，信用评分算法预测与收入相关的结果，从而纳入了就业和薪资方面的差距（2）。警务算法预测的是测量到的犯罪率，这也反映了对某些群体更严格的审查（42）。招聘算法预测雇佣决策或主管评分，这些都受到种族和性别偏见的影响（43）。甚至在国家层面设定商品定价的零售算法也会惩罚较贫困的家庭，导致这些家庭面临更高的价格（44）。

This mechanism of bias is particularly pernicious because it can arise from reasonable choices: Using traditional metrics of overall prediction quality, cost seemed to be an effective proxy for health yet still produced large biases. After completing the analyses described above, we contacted the algorithm manufacturer for an initial discussion of our results. In response, the manufacturer independently replicated our analyses on its national dataset of 3,695,943 commercially insured patients. This effort confirmed our results—by one measure of predictive bias calculated in their dataset, Black patients had 48,772 more active chronic conditions than White patients, conditional on risk score—illustrating how biases can indeed arise inadvertently.

这种偏见机制尤为有害，因为它可能源于看似合理的选择：使用传统的总体预测质量指标，成本似乎是健康状况的有效代理变量，但仍产生了巨大偏见。在完成上述分析后，我们联系了算法制造商，就我们的结果进行初步讨论。作为回应，该制造商在其包含3,695,943名商业保险患者的全国数据集上独立复制了我们的分析。这一努力证实了我们的结果——按照在其数据集中计算的一种预测偏见指标，在给定风险评分下，黑人患者比白人患者多出48,772种活跃慢性病——说明偏见确实可能在无意中产生。

To resolve the issue, we began to experiment with solutions together. As a first step, we suggested using the existing model infrastructure—sample, predictors (excluding race, as before), training process, and so forth—but changing the label: Rather than future cost, we created an index variable that combined health prediction with cost prediction. This approach reduced the number of excess active chronic conditions in Blacks, conditional on risk score, to 7758, an 84% reduction in bias. Building on these results, we are establishing an ongoing (unpaid) collaboration to convert the results of Table 3 into a better, scaled predictor of multidimensional health measures, with the goal of rolling these improvements out in a future round of algorithm development. Of course, our experience may not be typical of all algorithm developers in this sector. But because the manufacturer of the algorithm we study is widely viewed as an industry leader in data and analytics, we are hopeful that this endeavor will prompt other manufacturers to implement similar fixes.

为了解决这一问题，我们开始共同试验解决方案。作为第一步，我们建议保留现有的模型基础设施——样本、预测变量（与之前一样排除种族）、训练过程等——但改变标签：我们没有使用未来成本，而是创建了一个将健康预测与成本预测相结合的指数变量。这种方法将给定风险评分下黑人多出的活跃慢性病数量减少到7758种，使偏见减少了84%。在这些结果的基础上，我们正在建立一项持续的（无偿的）合作，以将表3的结果转化为更好、更大规模的多维健康指标预测器，目标是在未来一轮算法开发中推出这些改进。当然，我们的经验可能并不代表该行业所有算法开发者的情况。但是，由于我们所研究算法的制造商被广泛视为数据和分析领域的行业领导者，我们希望这一努力将促使其他制造商采取类似的修复措施。

These results suggest that label biases are fixable. Changing the procedures by which we fit algorithms (for instance, by using a new statistical technique for decorrelating predic- tors with race or other similar solutions) is not required. Rather, we must change the data we feed the algorithm—specifically, the labels we give it. Producing new labels requires deep understanding of the domain, the ability to identify and extract relevant data elements, and the capacity to iterate and experiment. But there is precedent for all of these functions in the literature and, more concretely, in the private companies that invest heavily in developing new and improved labels to predict factors such as consumer behavior (45). In addition, although health—as well as criminal justice, employment, and other socially important areas—presents substantial challenges to measurement, the importance of these sectors emphasizes the value of investing in such research. Because labels are the key determinant of both predictive quality and predictive bias, careful choice can allow us to enjoy the benefits of algorithmic predictions while minimizing their risks.

这些结果表明，标签偏见是可以修复的。无需改变我们拟合算法的程序（例如使用某种新的统计技术来消除预测变量与种族的相关性或其他类似解决方案）。相反，我们必须改变我们输入算法的数据——具体而言，是我们给它的标签。产生新标签需要深刻理解该领域、具备识别和提取相关数据要素的能力，以及迭代和实验的能力。但文献中以及更具体地在大量投资开发新改进标签以预测消费者行为等因素的私营公司中，所有这些职能都有先例（45）。此外，尽管医疗保健——以及刑事司法、就业和其他具有社会重要性的领域——在测量方面存在巨大挑战，但这些部门的重要性凸显了投资于此类研究的价值。由于标签是预测质量和预测偏见的关键决定因素，谨慎的选择可以让我们在享受算法预测带来的益处的同时，最大限度地降低其风险。

## REFERENCES AND NOTES

## 参考文献与注释

1. J. Angwin, J. Larson, S. Mattu, L. Kirchner, "Machine Bias," ProPublica (23 May 2016); [www\.propublica.org/article/machine-bias-risk-assessments-in-criminal-sentencing](http://www.propublica.org/article/machine-bias-risk-assessments-in-criminal-sentencing).

2. S. Barocas, A. D. Selbst, Calif. Law Rev. 104, 671 (2016).

3. A. Chouldechova, A. Roth, arXiv:1810.08810 \[cs.LG] (20 October 2018).

4. A. Datta, M. C. Tschantz, A. Datta, Proc. Privacy Enhancing Technol. 2015, 92–112 (2015).

5. L. Sweeney, Queue 11, 1–19 (2013).

6. M. Kay, C. Matuszek, S. A. Munson, in Proceedings of the 33rd Annual ACM Conference on Human Factors in Computing Systems (ACM, 2015), pp. 3819–3828.

7. B. F. Klare, M. J. Burge, J. C. Klontz, R. W. Vorder Bruegge, A. K. Jain, IEEE Trans. Inf. Forensics Security 7, 1789–1801 (2012).

8. J. Buolamwini, T. Gebru, in Proceedings of the Conference on Fairness, Accountability and Transparency (PMLR, 2018), pp. 77–91.

9. A. Caliskan, J. J. Bryson, A. Narayanan, Science 356, 183–186 (2017).

10. S. Corbett-Davies, S. Goel, arXiv:1808.00023 \[cs.CY] (31 July 2018).

11. M. De-Arteaga et al., arXiv:1901.09451 \[cs.IR] (27 January 2019).

12. M. Feldman, S. A. Friedler, J. Moeller, C. Scheidegger, S. Venkatasubramanian, in Proceedings of the 21st ACM SIGKDD International Conference on Knowledge Discovery and Data Mining (ACM, 2015), pp. 259–268.

13. J. Kleinberg, H. Lakkaraju, J. Leskovec, J. Ludwig, S. Mullainathan, Q. J. Econ. 133, 237–293 (2018).

14. C. S. Hong, A. L. Siegel, T. G. Ferris, Issue Brief (Commonwealth Fund) 19, 1–19 (2014).

15. N. McCall, J. Cromwell, C. Urato, "Evaluation of Medicare Care Management for High Cost Beneficiaries (CMHCB) Demonstration: Massachusetts General Hospital and Massachusetts General Physicians Organization (MGH)" (RTI International, 2010).

16. J. Hsu et al., Health Aff. 36, 876–884 (2017).

17. L. Nelson, "Lessons from Medicare's demonstration projects on disease management and care coordination" (Working Paper 2012-01, Congressional Budget Office, 2012).

18. C. Vogeli et al., J. Gen. Intern. Med. 22 (suppl. 3), 391–395 (2007).

19. D. W. Bates, S. Saria, L. Ohno-Machado, A. Shah, G. Escobar, Health Aff. 33, 1123–1131 (2014).

20. J. Kleinberg, J. Ludwig, S. Mullainathan, Z. Obermeyer, Am. Econ. Rev. 105, 491–495 (2015).

21. G. Hileman, S. Steele, "Accuracy of claims-based risk scoring models" (Society of Actuaries, 2016).

22. J. Kleinberg, S. Mullainathan, M. Raghavan, arXiv:1609.05807 \[cs.LG] (19 September 2016).

23. A. Chouldechova, Big Data 5, 153–163 (2017).

24. V. de Groot, H. Beckerman, G. J. Lankhorst, L. M. Bouter, J. Clin. Epidemiol. 56, 221–229 (2003).

25. J. J. Gagne, R. J. Glynn, J. Avorn, R. Levin, S. Schneeweiss, J. Clin. Epidemiol. 64, 749–759 (2011).

26. A. K. Parekh, M. B. Barton, JAMA 303, 1303–1304 (2010).

27. D. Ettehad et al., Lancet 387, 957–967 (2016).

28. K.-T. Khaw et al., BMJ 322, 15 (2001).

29. K. Fiscella, P. Franks, M. R. Gold, C. M. Clancy, JAMA 283, 2579–2584 (2000).

30. N. E. Adler, K. Newman, Health Aff. 21, 60–76 (2002).

31. N. E. Adler, W. T. Boyce, M. A. Chesney, S. Folkman, S. L. Syme, JAMA 269, 3140–3145 (1993).

32. M. Alsan, O. Garrick, G. C. Graziani, "Does diversity matter for health? Experimental evidence from Oakland" (National Bureau of Economic Research, 2018).

33. K. Armstrong, K. L. Ravenell, S. McMurphy, M. Putt, Am. J. Public Health 97, 1283–1289 (2007).

34. M. Alsan, M. Wanamaker, Q. J. Econ. 133, 407–455 (2018).

35. M. van Ryn, J. Burke, Soc. Sci. Med. 50, 813–828 (2000).

36. K. M. Hoffman, S. Trawalter, J. R. Axt, M. N. Oliver, Proc. Natl. Acad. Sci. U.S.A. 113, 4296–4301 (2016).

37. J. J. Escarce, F. W. Puffer, in Racial and Ethnic Differences in the Health of Older Americans (National Academies Press, 1997), chap. 6; [www\.ncbi.nlm.nih.gov/books/NBK109841/](http://www.ncbi.nlm.nih.gov/books/NBK109841/).

38. S. Passi, S. Barocas, arXiv:1901.02547 \[cs.CY] (8 January 2019).

39. S. Mullainathan, Z. Obermeyer, Am. Econ. Rev. 107, 476–480 (2017).

40. K. E. Joynt Maddox et al., Health Serv. Res. 54, 327–336 (2019).

41. K. E. Joynt Maddox, M. Reidhead, A. C. Qi, D. R. Nerenz, JAMA Intern. Med. 179, 769–776 (2019).

42. K. Lum, W. Isaac, Significance 13, 14–19 (2016).

43. I. Ajunwa, "The Paradox of Automation as Anti-Bias Intervention," available at SSRN (2016); <https://ssrn.com/abstract=2746078>.

44. S. DellaVigna, M. Gentzkow, "Uniform pricing in US retail chains" (National Bureau of Economic Research, 2017).

45. C. A. Gomez-Uribe, N. Hunt, ACM Trans. Manag. Inf. Syst. 6, 13 (2016).

## ACKNOWLEDGMENTS

## 致谢

We thank S. Lakhtakia, Z. Li, K. Lin, and R. Mahadeshwar for research assistance and D. Buefort and E. Maher for data science expertise. Funding: This work was supported by a grant from the National Institute for Health Care Management Foundation.

我们感谢S. Lakhtakia、Z. Li、K. Lin和R. Mahadeshwar提供的研究协助，以及D. Buefort和E. Maher提供的数据科学专业知识。资助：本研究得到美国国家卫生保健管理研究所基金会的资助。

Author contributions: Z.O. and S.M. designed the study, obtained funding, and conducted the analyses. All authors contributed to reviewing findings and writing the manuscript. Competing

作者贡献：Z.O.和S.M.设计了研究、获得了资助并进行了分析。所有作者均参与了研究结果的审阅和手稿撰写。利益竞争：

interests: The analysis was completely independent: None of the authors had any contact with the algorithm's manufacturer until after it was complete. No authors received compensation, in any form, from the manufacturer or have any commercial interests in the manufacturer or competing entities or products. There were no confidentiality agreements that limited reporting of the work or its results, no material transfer agreements, no oversight in the preparation of this article (besides ethical oversight from the approving IRB, which was based at a non-profit academic health system), and no formal relationship of any kind between any of the authors and the manufacturer.

该分析完全独立：在分析完成之前，任何作者均未与算法制造商有任何接触。没有任何作者从制造商处获得任何形式的报酬，或在制造商及竞争实体或产品中拥有任何商业利益。没有任何保密协议限制本工作或其结果的报告，没有材料转移协议，在本文撰写过程中也没有任何外部监督（除了来自批准本项目的非营利性学术卫生系统机构审查委员会的伦理监督），并且任何作者与制造商之间不存在任何形式的正式关系。

Data and materials availability: Because the data used in this analysis are protected health information, they cannot be made publicly available. We provide instead a synthetic dataset (using the R package synthpop) and all code necessary to reproduce our analyses at <https://gitlab.com/labsysmed/dissecting-bias>.

数据与材料可用性：由于本分析使用的数据属于受保护的健康信息，因此无法公开提供。我们改为提供合成数据集（使用R语言包synthpop生成）以及在 <https://gitlab.com/labsysmed/dissecting-bias> 上复现我们分析所需的全部代码。

## SUPPLEMENTARY MATERIALS

## 补充材料

science.sciencemag.org/content/366/6464/447/suppl/DC1 Materials and Methods

Figs. S1 to S5

图S1至图S5

Tables S1 to S4

表S1至表S4

References (46–51)

参考文献（46–51）

8 March 2019; accepted 4 October 2019

2019年3月8日收到；2019年10月4日接受

10.1126/science.aax2342

<!-- PDF page 9 -->

## Dissecting racial bias in an algorithm used to manage the health of populations

## 剖析用于管理人群健康的算法中的种族偏见

Ziad Obermeyer, Brian Powers, Christine Vogeli and Sendhil Mullainathan

Science 366 (6464), 447-453.

《科学》366（6464），447–453。

DOI: 10.1126/science.aax2342

## Racial bias in health algorithms

## 健康算法中的种族偏见

The U.S. health care system uses commercial algorithms to guide health decisions. Obermeyer et al. find evidence of racial bias in one widely used algorithm, such that Black patients assigned the same level of risk by the algorithm are sicker than White patients (see the Perspective by Benjamin). The authors estimated that this racial bias reduces the number of Black patients identified for extra care by more than half. Bias occurs because the algorithm uses health costs as a proxy for health needs. Less money is spent on Black patients who have the same level of need, and the algorithm thus falsely concludes that Black patients are healthier than equally sick White patients. Reformulating the algorithm so that it no longer uses costs as a proxy for needs eliminates the racial bias in predicting who needs extra care.

美国卫生系统使用商业算法来指导健康决策。Obermeyer等人在一种广泛使用的算法中发现了种族偏见的证据，即被算法赋予相同风险等级的黑人患者比白人患者病得更重（参见Benjamin的观点文章）。作者估计，这种种族偏见使被识别需要额外护理的黑人患者数量减少了一半以上。偏见产生的原因在于算法使用医疗成本作为健康需求的代理变量。在相同需求水平下，花在黑人患者身上的钱更少，因此算法错误地得出结论，认为黑人患者比同样生病的白人患者更健康。重构算法使其不再使用成本作为需求的代理变量，消除了在预测谁需要额外护理方面的种族偏见。

Science, this issue p. 447; see also p. 421

《科学》，本期第447页；另见第421页

<table><tr><td>ARTICLE TOOLS</td><td>http://science.sciencemag.org/content/366/6464/447</td></tr><tr><td>SUPPLEMENTARY MATERIALS</td><td>http://science.sciencemag.org/content/suppl/2019/10/23/366.6464.447.DC1</td></tr><tr><td>RELATED CONTENT</td><td>http://science.sciencemag.org/content/sci/366/6464/421.full file:/content</td></tr><tr><td>REFERENCES</td><td>This article cites 34 articles, 7 of which you can access for free http://science.sciencemag.org/content/366/6464/447#BIBL</td></tr><tr><td>PERMISSIONS</td><td>http://www.sciencemag.org/help/reprints-and-permissions</td></tr></table>

Use of this article is subject to the Terms of Service

本文的使用须遵守服务条款
